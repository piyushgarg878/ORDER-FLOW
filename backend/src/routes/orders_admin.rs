//! Shop-owner dashboard reads (session auth, account-scoped; another account's
//! bot is a 404, ADR 076): the shop's orders list and its paired owner chats.
//! Deciding an order stays in the owner chat (ADR 062), so these are read-only.

use axum::{
    extract::{Path, Query, State},
    Json,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{auth::AuthAccount, error::AppError, state::AppState};

const DEFAULT_LIMIT: i64 = 30;
const MAX_LIMIT: i64 = 100;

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
struct OrderDto {
    id: Uuid,
    number: i32,
    channel: String,
    customer_name: Option<String>,
    items: sqlx::types::Json<Value>,
    total_minor: i64,
    currency: String,
    status: String,
    created_at: DateTime<Utc>,
    decided_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
pub struct ListQuery {
    status: Option<String>,
    limit: Option<i64>,
    /// Order number to page from: returns orders numbered below it.
    before: Option<i32>,
}

/// Newest first. `before` pages by the per-shop order number, which is unique and
/// monotonic, so pages never skip or repeat when new orders arrive meanwhile.
pub async fn list_orders(
    State(st): State<AppState>,
    a: AuthAccount,
    Path(bot): Path<Uuid>,
    Query(q): Query<ListQuery>,
) -> Result<Json<Value>, AppError> {
    own_bot(&st, a.account_id, bot).await?;
    if let Some(s) = q.status.as_deref() {
        if !["pending_owner", "confirmed", "rejected"].contains(&s) {
            return Err(AppError::BadRequest("Unknown status".into()));
        }
    }
    let limit = q.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT);
    let mut rows = sqlx::query_as::<_, OrderDto>(
        "SELECT id, number, channel, customer_name, items, total_minor, currency, status, created_at, decided_at
         FROM orders
         WHERE bot_id = $1 AND ($2::text IS NULL OR status = $2) AND ($3::int IS NULL OR number < $3)
         ORDER BY number DESC LIMIT $4",
    )
    .bind(bot)
    .bind(q.status.as_deref())
    .bind(q.before)
    .bind(limit + 1)
    .fetch_all(&st.db)
    .await?;
    let has_more = rows.len() as i64 > limit;
    rows.truncate(limit as usize);

    let counts: Vec<(String, i64)> =
        sqlx::query_as("SELECT status, count(*) FROM orders WHERE bot_id = $1 GROUP BY status")
            .bind(bot)
            .fetch_all(&st.db)
            .await?;
    let count = |s: &str| {
        counts
            .iter()
            .find(|(k, _)| k == s)
            .map(|(_, n)| *n)
            .unwrap_or(0)
    };
    Ok(Json(json!({
        "orders": rows,
        "hasMore": has_more,
        "counts": {
            "pending_owner": count("pending_owner"),
            "confirmed": count("confirmed"),
            "rejected": count("rejected"),
        },
    })))
}

#[derive(Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct OwnerDto {
    channel: String,
    name: Option<String>,
    created_at: DateTime<Utc>,
}

/// Chats that receive new orders and may confirm them. Chat ids are not exposed.
pub async fn list_owners(
    State(st): State<AppState>,
    a: AuthAccount,
    Path(bot): Path<Uuid>,
) -> Result<Json<Vec<OwnerDto>>, AppError> {
    own_bot(&st, a.account_id, bot).await?;
    let rows = sqlx::query_as::<_, OwnerDto>(
        "SELECT channel, name, created_at FROM bot_owners WHERE bot_id = $1 ORDER BY created_at",
    )
    .bind(bot)
    .fetch_all(&st.db)
    .await?;
    Ok(Json(rows))
}
