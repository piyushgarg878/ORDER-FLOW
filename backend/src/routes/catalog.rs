//! Shop-owner setup API (session auth, account-scoped like the other bot
//! routes; another account's bot is a 404): catalog and owner pairing code.

use axum::{
    extract::{Path, State},
    Json,
};
use rand::Rng;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{auth::AuthAccount, crypto::sha256_hex, error::AppError, state::AppState};

const MAX_PRODUCTS: i64 = 500;
const CODE_TTL_MINUTES: i32 = 15;

async fn own_bot(st: &AppState, account_id: Uuid, bot_id: Uuid) -> Result<(), AppError> {
    let ok: Option<(Uuid,)> =
        sqlx::query_as("SELECT id FROM bots WHERE id = $1 AND account_id = $2")
            .bind(bot_id)
            .bind(account_id)
            .fetch_optional(&st.db)
            .await?;
    ok.map(|_| ())
        .ok_or_else(|| AppError::NotFound("Bot not found".into()))
}

#[derive(Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct ProductDto {
    id: Uuid,
    name: String,
    aliases: Vec<String>,
    unit: String,
    price_minor: i64,
    active: bool,
}

const COLS: &str = "id, name, aliases, unit, price_minor, active";

pub async fn list(
    State(st): State<AppState>,
    a: AuthAccount,
    Path(bot): Path<Uuid>,
) -> Result<Json<Vec<ProductDto>>, AppError> {
    own_bot(&st, a.account_id, bot).await?;
    let rows = sqlx::query_as::<_, ProductDto>(&format!(
        "SELECT {COLS} FROM products WHERE bot_id = $1 ORDER BY active DESC, name LIMIT {MAX_PRODUCTS}"
    ))
    .bind(bot)
    .fetch_all(&st.db)
    .await?;
    Ok(Json(rows))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewProduct {
    name: String,
    #[serde(default)]
    aliases: Vec<String>,
    unit: Option<String>,
    price_minor: i64,
}

fn clean(s: &str, max: usize) -> String {
    s.trim().chars().take(max).collect()
}

pub async fn create(
    State(st): State<AppState>,
    a: AuthAccount,
    Path(bot): Path<Uuid>,
    Json(b): Json<NewProduct>,
) -> Result<Json<ProductDto>, AppError> {
    own_bot(&st, a.account_id, bot).await?;
    let name = clean(&b.name, 80);
    if name.is_empty() || !(0..=1_000_000_000).contains(&b.price_minor) {
        return Err(AppError::BadRequest(
            "Need a name and a price of 0 or more".into(),
        ));
    }
    let aliases: Vec<String> = b
        .aliases
        .iter()
        .map(|s| clean(s, 40).to_lowercase())
        .filter(|s| !s.is_empty())
        .take(10)
        .collect();
    let unit = clean(b.unit.as_deref().unwrap_or("pc"), 12).to_lowercase();
    let (n,): (i64,) = sqlx::query_as("SELECT count(*) FROM products WHERE bot_id = $1")
        .bind(bot)
        .fetch_one(&st.db)
        .await?;
    if n >= MAX_PRODUCTS {
        return Err(AppError::BadRequest("Catalog is full".into()));
    }
    let res = sqlx::query_as::<_, ProductDto>(&format!(
        "INSERT INTO products (id, bot_id, name, aliases, unit, price_minor)
         VALUES ($1,$2,$3,$4,$5,$6) RETURNING {COLS}"
    ))
    .bind(Uuid::new_v4())
    .bind(bot)
    .bind(&name)
    .bind(&aliases)
    .bind(if unit.is_empty() { "pc".into() } else { unit })
    .bind(b.price_minor)
    .fetch_one(&st.db)
    .await;
    match res {
        Ok(p) => Ok(Json(p)),
        Err(sqlx::Error::Database(d)) if d.is_unique_violation() => Err(AppError::Conflict(
            "A product with that name already exists".into(),
        )),
        Err(e) => Err(e.into()),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PatchProduct {
    price_minor: Option<i64>,
    active: Option<bool>,
}

pub async fn patch(
    State(st): State<AppState>,
    a: AuthAccount,
    Path((bot, pid)): Path<(Uuid, Uuid)>,
    Json(b): Json<PatchProduct>,
) -> Result<Json<ProductDto>, AppError> {
    own_bot(&st, a.account_id, bot).await?;
    if b.price_minor
        .is_some_and(|p| !(0..=1_000_000_000).contains(&p))
    {
        return Err(AppError::BadRequest("Bad price".into()));
    }
    let p = sqlx::query_as::<_, ProductDto>(&format!(
        "UPDATE products SET price_minor = COALESCE($3, price_minor), active = COALESCE($4, active),
             updated_at = now() WHERE id = $1 AND bot_id = $2 RETURNING {COLS}"
    ))
    .bind(pid)
    .bind(bot)
    .bind(b.price_minor)
    .bind(b.active)
    .fetch_optional(&st.db)
    .await?
    .ok_or_else(|| AppError::NotFound("Product not found".into()))?;
    Ok(Json(p))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CodeDto {
    code: String,
    expires_in_minutes: i32,
}

/// A fresh single-use code. The shop owner sends `/owner CODE` to their own bot
/// from the chat that should receive and confirm orders.
pub async fn owner_code(
    State(st): State<AppState>,
    a: AuthAccount,
    Path(bot): Path<Uuid>,
) -> Result<Json<CodeDto>, AppError> {
    own_bot(&st, a.account_id, bot).await?;
    // No look-alike characters; 8 chars from 31 symbols is about 40 bits.
    const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let code: String = {
        let mut rng = rand::thread_rng();
        (0..8)
            .map(|_| ALPHABET[rng.gen_range(0..ALPHABET.len())] as char)
            .collect()
    };
    sqlx::query(
        "DELETE FROM owner_codes WHERE bot_id = $1 AND (used_at IS NOT NULL OR expires_at < now())",
    )
    .bind(bot)
    .execute(&st.db)
    .await?;
    sqlx::query(
        "INSERT INTO owner_codes (code_hash, bot_id, expires_at)
         VALUES ($1, $2, now() + make_interval(mins => $3))",
    )
    .bind(sha256_hex(&code))
    .bind(bot)
    .bind(CODE_TTL_MINUTES)
    .execute(&st.db)
    .await?;
    Ok(Json(CodeDto {
        code,
        expires_in_minutes: CODE_TTL_MINUTES,
    }))
}
