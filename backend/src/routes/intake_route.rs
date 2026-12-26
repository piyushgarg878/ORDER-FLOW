//! n8n -> ORDER-INTAKE-ENGINE (HMAC-signed, like the other internal routes).

use axum::{body::Bytes, extract::State, http::HeaderMap, Json};

use super::internal::verify_signed;
use crate::{
    error::AppError,
    order_intake_engine::{self, ParseReq, ParseResult},
    state::AppState,
};

pub async fn parse(
    State(st): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<ParseResult>, AppError> {
    verify_signed(&st, &headers, &body)?;
    let r: ParseReq =
        serde_json::from_slice(&body).map_err(|e| AppError::BadRequest(e.to_string()))?;
    Ok(Json(
        order_intake_engine::parse(&st.db, &st.intake, r).await?,
    ))
}

// ---------------------------------------------------- shop-owner view (session auth)

use axum::extract::{Path, Query};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use crate::auth::AuthAccount;

#[derive(Deserialize)]
pub struct ListQuery {
    limit: Option<i64>,
}

#[derive(Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct ParseDto {
    id: Uuid,
    created_at: DateTime<Utc>,
    input_type: String,
    #[sqlx(rename = "raw_text")]
    text: Option<String>,
    status: String,
    reason: Option<String>,
    items: Option<Value>,
    lines: Value,
    problems: Value,
    confidence: Option<f32>,
    provider: Option<String>,
    model: Option<String>,
    llm_called: bool,
    latency_ms: Option<i32>,
    tokens_in: Option<i32>,
    tokens_out: Option<i32>,
}

/// Recent parses for one of the account's bots, newest first (quality and cost review).
/// Another account's bot is a 404, like the other bot routes.
pub async fn list(
    State(st): State<AppState>,
    a: AuthAccount,
    Path(bot): Path<Uuid>,
    Query(q): Query<ListQuery>,
) -> Result<Json<Vec<ParseDto>>, AppError> {
    let owns: Option<(Uuid,)> =
        sqlx::query_as("SELECT id FROM bots WHERE id = $1 AND account_id = $2")
            .bind(bot)
            .bind(a.account_id)
            .fetch_optional(&st.db)
            .await?;
    owns.ok_or_else(|| AppError::NotFound("Bot not found".into()))?;
    let rows = sqlx::query_as::<_, ParseDto>(
        "SELECT id, created_at, input_type, raw_text, status, reason, items, lines, problems, confidence,
                provider, model, llm_called, latency_ms, tokens_in, tokens_out
         FROM intake_parses WHERE bot_id = $1 ORDER BY created_at DESC LIMIT $2",
    )
    .bind(bot)
    .bind(q.limit.unwrap_or(50).clamp(1, 200))
    .fetch_all(&st.db)
    .await?;
    Ok(Json(rows))
}
