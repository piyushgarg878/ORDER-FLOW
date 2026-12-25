use axum::{
    extract::State,
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use chrono::{Duration, Utc};
use serde::Deserialize;
use serde_json::json;
use uuid::Uuid;

use crate::{auth::*, crypto::*, error::AppError, state::AppState};

#[derive(Deserialize)]
pub struct LoginBody {
    email: String,
    password: String,
}

fn cookie(st: &AppState, value: &str, max_age: i64) -> HeaderValue {
    let secure = if st.cfg.cookie_secure { "; Secure" } else { "" };
    HeaderValue::from_str(&format!(
        "{COOKIE}={value}; HttpOnly; SameSite=Lax; Path=/; Max-Age={max_age}{secure}"
    ))
    .expect("cookie header")
}

pub async fn login(
    State(st): State<AppState>,
    Json(b): Json<LoginBody>,
) -> Result<Response, AppError> {
    let email = b.email.trim().to_lowercase();
    if st.login_limiter.blocked(&email) {
        return Err(AppError::TooMany(
            "Too many attempts. Try again in a few minutes.".into(),
        ));
    }
    let row: Option<(Uuid, String)> = sqlx::query_as(
        "SELECT id, password_hash FROM accounts WHERE email = $1 AND status = 'active'",
    )
    .bind(&email)
    .fetch_optional(&st.db)
    .await?;
    // Always run one argon2 verify so unknown emails cost the same time.
    let ok = match &row {
        Some((_, h)) => verify_password(&b.password, h),
        None => {
            verify_password(&b.password, &st.dummy_hash);
            false
        }
    };
    let (id, _) = match (ok, row) {
        (true, Some(r)) => r,
        _ => {
            st.login_limiter.fail(&email);
            return Err(AppError::Unauthorized);
        }
    };
    st.login_limiter.clear(&email);
    let token = random_token();
    sqlx::query("INSERT INTO sessions (id_hash, account_id, expires_at) VALUES ($1, $2, $3)")
        .bind(sha256_hex(&token))
        .bind(id)
        .bind(Utc::now() + Duration::days(SESSION_DAYS))
        .execute(&st.db)
        .await?;
    // Opportunistic cleanup keeps the table small without a scheduler.
    sqlx::query("DELETE FROM sessions WHERE expires_at < now()")
        .execute(&st.db)
        .await?;
    let mut headers = HeaderMap::new();
    headers.insert(
        header::SET_COOKIE,
        cookie(&st, &token, SESSION_DAYS * 86400),
    );
    Ok((headers, Json(json!({ "id": id, "email": email }))).into_response())
}

pub async fn logout(
    State(st): State<AppState>,
    parts: axum::http::request::Parts,
) -> Result<Response, AppError> {
    if let Some(t) = read_cookie(&parts) {
        sqlx::query("DELETE FROM sessions WHERE id_hash = $1")
            .bind(sha256_hex(&t))
            .execute(&st.db)
            .await?;
    }
    let mut headers = HeaderMap::new();
    headers.insert(header::SET_COOKIE, cookie(&st, "", 0));
    Ok((StatusCode::NO_CONTENT, headers).into_response())
}

/// 401 without a session; the frontend treats that as "signed out".
pub async fn me(acct: AuthAccount) -> Json<serde_json::Value> {
    Json(json!({ "id": acct.account_id, "email": acct.email }))
}
