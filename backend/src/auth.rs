//! Backend-owned sessions (ADR 020): opaque random cookie, sha256 stored in Postgres.

use argon2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use axum::{
    extract::FromRequestParts,
    http::{header, request::Parts},
};
use uuid::Uuid;

use crate::{crypto::sha256_hex, error::AppError, state::AppState};

pub const COOKIE: &str = "of_session";
pub const SESSION_DAYS: i64 = 30;

pub fn hash_password(pw: &str) -> anyhow::Result<String> {
    let salt = SaltString::generate(&mut rand::thread_rng());
    Argon2::default()
        .hash_password(pw.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| anyhow::anyhow!("hash failed: {e}"))
}

pub fn verify_password(pw: &str, hash: &str) -> bool {
    PasswordHash::new(hash)
        .map(|h| Argon2::default().verify_password(pw.as_bytes(), &h).is_ok())
        .unwrap_or(false)
}

pub fn read_cookie(parts: &Parts) -> Option<String> {
    let raw = parts.headers.get(header::COOKIE)?.to_str().ok()?;
    raw.split(';')
        .filter_map(|c| c.trim().split_once('='))
        .find(|(k, _)| *k == COOKIE)
        .map(|(_, v)| v.to_string())
}

/// The signed-in account. Every account-scoped handler takes this and filters by it.
pub struct AuthAccount {
    pub account_id: Uuid,
    pub email: String,
}

impl FromRequestParts<AppState> for AuthAccount {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, AppError> {
        let token = read_cookie(parts).ok_or(AppError::Unauthorized)?;
        let row: Option<(Uuid, String)> = sqlx::query_as(
            "SELECT a.id, a.email FROM sessions s JOIN accounts a ON a.id = s.account_id
             WHERE s.id_hash = $1 AND s.expires_at > now() AND a.status = 'active'",
        )
        .bind(sha256_hex(&token))
        .fetch_optional(&state.db)
        .await?;
        let (account_id, email) = row.ok_or(AppError::Unauthorized)?;
        Ok(AuthAccount { account_id, email })
    }
}
