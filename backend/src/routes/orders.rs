//! Order intake, n8n side (ADR 059 to 063). Every route is HMAC-signed like
//! `/internal/send`. n8n parses messages and proposes; this module validates
//! against the catalog, prices the order and commits state. n8n never sends a
//! price or a total, and only a registered owner chat can decide an order.

use axum::{body::Bytes, extract::State, http::HeaderMap, Json};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

use super::internal::verify_signed;
use crate::{crypto::sha256_hex, error::AppError, state::AppState};

const MAX_LINES: usize = 30;
const MAX_QTY_MILLI: i64 = 100_000_000; // 100,000 units
const CURRENCY: &str = "INR";

fn parse<T: DeserializeOwned>(st: &AppState, h: &HeaderMap, body: &[u8]) -> Result<T, AppError> {
    verify_signed(st, h, body)?;
    serde_json::from_slice(body).map_err(|e| AppError::BadRequest(e.to_string()))
}

#[derive(Serialize, Deserialize, Clone)]
struct Line {
    product_id: Uuid,
    name: String,
    unit: String,
    qty_milli: i64,
    price_minor: i64,
    line_minor: i64,
}

#[derive(Serialize, sqlx::FromRow)]
struct OrderRow {
    id: Uuid,
    number: i32,
    channel: String,
    conversation_id: String,
    customer_name: Option<String>,
    items: sqlx::types::Json<Vec<Line>>,
    total_minor: i64,
    currency: String,
    status: String,
}

const ORDER_COLS: &str =
    "id, number, channel, conversation_id, customer_name, items, total_minor, currency, status";

fn order_json(o: &OrderRow) -> Value {
    json!({
        "id": o.id, "number": o.number, "status": o.status, "channel": o.channel,
        "conversation_id": o.conversation_id, "customer_name": o.customer_name,
        "items": o.items.0, "total_minor": o.total_minor, "currency": o.currency,
    })
}

// ---------------------------------------------------------------- context

#[derive(Deserialize)]
struct ContextReq {
    bot_id: Uuid,
    channel: String,
    conversation_id: String,
}

/// Who is talking (owner or customer) and what the shop sells, in one call.
pub async fn context(
    State(st): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<Value>, AppError> {
    let r: ContextReq = parse(&st, &headers, &body)?;
    let bot: Option<(String,)> = sqlx::query_as("SELECT name FROM bots WHERE id = $1")
        .bind(r.bot_id)
        .fetch_optional(&st.db)
        .await?;
    let (shop,) = bot.ok_or_else(|| AppError::NotFound("Unknown bot".into()))?;
    let (is_owner,): (bool,) = sqlx::query_as(
        "SELECT EXISTS (SELECT 1 FROM bot_owners WHERE bot_id = $1 AND channel = $2 AND conversation_id = $3)",
    )
    .bind(r.bot_id)
    .bind(&r.channel)
    .bind(&r.conversation_id)
    .fetch_one(&st.db)
    .await?;
    let products: Vec<(Uuid, String, Vec<String>, String, i64)> = sqlx::query_as(
        "SELECT id, name, aliases, unit, price_minor FROM products
         WHERE bot_id = $1 AND active ORDER BY name LIMIT 500",
    )
    .bind(r.bot_id)
    .fetch_all(&st.db)
    .await?;
    let products: Vec<Value> = products
        .into_iter()
        .map(|(id, name, aliases, unit, price)| {
            json!({"id": id, "name": name, "aliases": aliases, "unit": unit, "price_minor": price})
        })
        .collect();
    Ok(Json(json!({
        "shop": shop,
        "role": if is_owner { "owner" } else { "customer" },
        "currency": CURRENCY,
        "products": products,
    })))
}

// ------------------------------------------------------------ create order

#[derive(Deserialize)]
struct ItemReq {
    product_id: Uuid,
    qty_milli: i64,
}

#[derive(Deserialize)]
struct CreateReq {
    bot_id: Uuid,
    event_id: String,
    channel: String,
    conversation_id: String,
    customer_name: Option<String>,
    /// ORDER-INTAKE-ENGINE parse this order came from (kept as metadata); must belong to the same bot.
    intake_parse_id: Option<Uuid>,
    items: Vec<ItemReq>,
}

/// Idempotent on `(bot_id, event_id)`: a retried event returns the same order
/// with `created: false`.
pub async fn create(
    State(st): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<Value>, AppError> {
    let r: CreateReq = parse(&st, &headers, &body)?;
    if r.items.is_empty() || r.items.len() > MAX_LINES {
        return Err(AppError::BadRequest(format!("1 to {MAX_LINES} lines")));
    }
    if r.items
        .iter()
        .any(|i| i.qty_milli <= 0 || i.qty_milli > MAX_QTY_MILLI)
    {
        return Err(AppError::BadRequest("Quantity out of range".into()));
    }
    if r.event_id.is_empty() || r.event_id.len() > 100 || r.conversation_id.len() > 100 {
        return Err(AppError::BadRequest("Bad event or conversation id".into()));
    }
    let name = r
        .customer_name
        .as_deref()
        .map(|n| n.chars().take(80).collect::<String>());

    let existing = fetch_by_event(&st, r.bot_id, &r.event_id).await?;
    let (order, created) = match existing {
        Some(o) => (o, false),
        None => match insert(&st, &r, name).await {
            Ok(o) => (o, true),
            // A concurrent retry won the race on (bot_id, event_id).
            Err(AppError::Conflict(_)) => (
                fetch_by_event(&st, r.bot_id, &r.event_id)
                    .await?
                    .ok_or_else(|| AppError::Conflict("Order conflict".into()))?,
                false,
            ),
            Err(e) => return Err(e),
        },
    };
    let owners: Vec<(String, String)> = sqlx::query_as(
        "SELECT channel, conversation_id FROM bot_owners WHERE bot_id = $1 ORDER BY created_at",
    )
    .bind(r.bot_id)
    .fetch_all(&st.db)
    .await?;
    let owners: Vec<Value> = owners
        .into_iter()
        .map(|(c, v)| json!({"channel": c, "conversation_id": v}))
        .collect();
    Ok(Json(
        json!({"created": created, "order": order_json(&order), "owners": owners}),
    ))
}

async fn fetch_by_event(
    st: &AppState,
    bot_id: Uuid,
    event_id: &str,
) -> Result<Option<OrderRow>, AppError> {
    Ok(sqlx::query_as::<_, OrderRow>(&format!(
        "SELECT {ORDER_COLS} FROM orders WHERE bot_id = $1 AND event_id = $2"
    ))
    .bind(bot_id)
    .bind(event_id)
    .fetch_optional(&st.db)
    .await?)
}

async fn insert(
    st: &AppState,
    r: &CreateReq,
    customer_name: Option<String>,
) -> Result<OrderRow, AppError> {
    let mut tx = st.db.begin().await?;
    // Price from the catalog, never from the caller. Unknown, inactive or
    // foreign-bot product ids are rejected.
    let ids: Vec<Uuid> = r.items.iter().map(|i| i.product_id).collect();
    let rows: Vec<(Uuid, String, String, i64)> = sqlx::query_as(
        "SELECT id, name, unit, price_minor FROM products WHERE bot_id = $1 AND active AND id = ANY($2)",
    )
    .bind(r.bot_id)
    .bind(&ids)
    .fetch_all(&mut *tx)
    .await?;
    let mut lines = Vec::new();
    let mut total: i64 = 0;
    for i in &r.items {
        let (_, name, unit, price) = rows
            .iter()
            .find(|p| p.0 == i.product_id)
            .ok_or_else(|| AppError::BadRequest("Unknown or inactive product".into()))?;
        // Integer math, rounded to the nearest minor unit.
        let line = (price * i.qty_milli + 500) / 1000;
        total += line;
        lines.push(Line {
            product_id: i.product_id,
            name: name.clone(),
            unit: unit.clone(),
            qty_milli: i.qty_milli,
            price_minor: *price,
            line_minor: line,
        });
    }
    let seq: Option<(i32,)> = sqlx::query_as(
        "UPDATE bots SET order_seq = order_seq + 1 WHERE id = $1 RETURNING order_seq",
    )
    .bind(r.bot_id)
    .fetch_optional(&mut *tx)
    .await?;
    let (number,) = seq.ok_or_else(|| AppError::NotFound("Unknown bot".into()))?;
    let res = sqlx::query_as::<_, OrderRow>(&format!(
        "INSERT INTO orders (id, bot_id, number, event_id, channel, conversation_id, customer_name, items, total_minor, currency, intake_parse_id)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,
                 (SELECT id FROM intake_parses WHERE id = $11 AND bot_id = $2)) RETURNING {ORDER_COLS}"
    ))
    .bind(Uuid::new_v4())
    .bind(r.bot_id)
    .bind(number)
    .bind(&r.event_id)
    .bind(&r.channel)
    .bind(&r.conversation_id)
    .bind(customer_name)
    .bind(sqlx::types::Json(&lines))
    .bind(total)
    .bind(CURRENCY)
    .bind(r.intake_parse_id)
    .fetch_one(&mut *tx)
    .await;
    match res {
        Ok(o) => {
            tx.commit().await?;
            Ok(o)
        }
        Err(sqlx::Error::Database(d)) if d.is_unique_violation() => {
            Err(AppError::Conflict("duplicate".into()))
        }
        Err(e) => Err(e.into()),
    }
}

// ------------------------------------------------------------------ decide

#[derive(Deserialize)]
struct DecideReq {
    bot_id: Uuid,
    number: i32,
    decision: String,
    channel: String,
    conversation_id: String,
}

/// Owner decision. Compare-and-set on status, so a double tap or a retried
/// event changes nothing the second time (`changed: false`).
pub async fn decide(
    State(st): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<Value>, AppError> {
    let r: DecideReq = parse(&st, &headers, &body)?;
    let status = match r.decision.as_str() {
        "confirm" => "confirmed",
        "reject" => "rejected",
        _ => {
            return Err(AppError::BadRequest(
                "decision must be confirm or reject".into(),
            ))
        }
    };
    let (is_owner,): (bool,) = sqlx::query_as(
        "SELECT EXISTS (SELECT 1 FROM bot_owners WHERE bot_id = $1 AND channel = $2 AND conversation_id = $3)",
    )
    .bind(r.bot_id)
    .bind(&r.channel)
    .bind(&r.conversation_id)
    .fetch_one(&st.db)
    .await?;
    if !is_owner {
        return Err(AppError::Forbidden("Not an owner of this shop".into()));
    }
    let updated = sqlx::query_as::<_, OrderRow>(&format!(
        "UPDATE orders SET status = $3, decided_at = now(), decided_by = $4
         WHERE bot_id = $1 AND number = $2 AND status = 'pending_owner' RETURNING {ORDER_COLS}"
    ))
    .bind(r.bot_id)
    .bind(r.number)
    .bind(status)
    .bind(format!("{}:{}", r.channel, r.conversation_id))
    .fetch_optional(&st.db)
    .await?;
    if let Some(o) = updated {
        return Ok(Json(json!({"changed": true, "order": order_json(&o)})));
    }
    let o = sqlx::query_as::<_, OrderRow>(&format!(
        "SELECT {ORDER_COLS} FROM orders WHERE bot_id = $1 AND number = $2"
    ))
    .bind(r.bot_id)
    .bind(r.number)
    .fetch_optional(&st.db)
    .await?
    .ok_or_else(|| AppError::NotFound("No such order".into()))?;
    Ok(Json(json!({"changed": false, "order": order_json(&o)})))
}

// ------------------------------------------------------------- owner claim

#[derive(Deserialize)]
struct ClaimReq {
    bot_id: Uuid,
    channel: String,
    conversation_id: String,
    name: Option<String>,
    code: String,
}

/// Pairing: a chat that presents a valid single-use code becomes an owner chat.
pub async fn claim(
    State(st): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<Value>, AppError> {
    let r: ClaimReq = parse(&st, &headers, &body)?;
    let hash = sha256_hex(&r.code.trim().to_uppercase());
    let mut tx = st.db.begin().await?;
    let used = sqlx::query(
        "UPDATE owner_codes SET used_at = now()
         WHERE code_hash = $1 AND bot_id = $2 AND used_at IS NULL AND expires_at > now()",
    )
    .bind(&hash)
    .bind(r.bot_id)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if used == 0 {
        return Ok(Json(json!({"ok": false})));
    }
    sqlx::query(
        "INSERT INTO bot_owners (bot_id, channel, conversation_id, name) VALUES ($1,$2,$3,$4)
         ON CONFLICT DO NOTHING",
    )
    .bind(r.bot_id)
    .bind(&r.channel)
    .bind(&r.conversation_id)
    .bind(
        r.name
            .as_deref()
            .map(|n| n.chars().take(80).collect::<String>()),
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({"ok": true})))
}
