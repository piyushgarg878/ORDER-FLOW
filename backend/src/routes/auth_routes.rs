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

/// Shared account used by the temporary open sign-in mode (ADR 043).
const OPEN_MODE_EMAIL: &str = "dev@orderflow.local";

/// Creates a session for `id` and returns the Set-Cookie header map.
async fn start_session(st: &AppState, id: Uuid) -> Result<HeaderMap, AppError> {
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
    headers.insert(header::SET_COOKIE, cookie(st, &token, SESSION_DAYS * 86400));
    Ok(headers)
}

/// Tells the login page whether the temporary open sign-in mode is on (so it can warn).
pub async fn mode(State(st): State<AppState>) -> Json<serde_json::Value> {
    Json(json!({ "open": st.cfg.auth_open }))
}

/// TEMPORARY (ADR 043): any credentials sign in as the one shared dev account.
async fn open_login(st: &AppState) -> Result<Response, AppError> {
    let existing: Option<(Uuid,)> = sqlx::query_as("SELECT id FROM accounts WHERE email = $1")
        .bind(OPEN_MODE_EMAIL)
        .fetch_optional(&st.db)
        .await?;
    let id = match existing {
        Some((id,)) => id,
        None => {
            // Random unusable password: this account can only be entered through open mode.
            sqlx::query(
                "INSERT INTO accounts (id, email, password_hash) VALUES ($1, $2, $3)
                 ON CONFLICT (email) DO NOTHING",
            )
            .bind(Uuid::new_v4())
            .bind(OPEN_MODE_EMAIL)
            .bind(hash_password(&random_token())?)
            .execute(&st.db)
            .await?;
            let (id,): (Uuid,) = sqlx::query_as("SELECT id FROM accounts WHERE email = $1")
                .bind(OPEN_MODE_EMAIL)
                .fetch_one(&st.db)
                .await?;
            id
        }
    };
    tracing::warn!("open sign-in used (AUTH_MODE=open): signed in as the shared dev account");
    let headers = start_session(st, id).await?;
    Ok((headers, Json(json!({ "id": id, "email": OPEN_MODE_EMAIL }))).into_response())
}

pub async fn login(
    State(st): State<AppState>,
    Json(b): Json<LoginBody>,
) -> Result<Response, AppError> {
    if st.cfg.auth_open {
        return open_login(&st).await;
    }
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
    let headers = start_session(&st, id).await?;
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
