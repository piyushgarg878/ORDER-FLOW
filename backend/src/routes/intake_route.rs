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
