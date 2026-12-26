//! Public web chat endpoints (ADR 052 to 056). Everything here is reachable by
//! anyone on the internet, so every handler resolves the shop from the key first,
//! checks the browser origin, applies limits, and scopes every query by that shop.

use std::time::Duration;

use axum::{
    extract::{DefaultBodyLimit, Path, Query, State},
    http::{header, HeaderMap, HeaderName, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    channel::{Message, MessageKind, Sender},
    crypto::{random_token, sha256_hex},
    dispatcher::enqueue_event,
    error::AppError,
    state::AppState,
};

const WIDGET_JS: &str = include_str!("../web_assets/widget.js");
const MAX_TEXT_CHARS: usize = 1000;
const MAX_BODY_BYTES: usize = 4096;
const MAX_UNANSWERED: i64 = 5;
const MAX_PENDING_PER_SHOP: i64 = 200;
const HOUR: Duration = Duration::from_secs(3600);
const MINUTE: Duration = Duration::from_secs(60);

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/web/v1/widget.js", get(widget_js))
        .route("/web/v1/{key}/config", get(config).options(preflight))
        .route(
            "/web/v1/{key}/session",
            post(new_session).options(preflight),
        )
        .route(
            "/web/v1/{key}/messages",
            get(poll).post(send).options(preflight),
        )
        .route("/web/v1/{key}/chat", get(chat_page))
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
}

/// Per-shop settings stored in `bot_channels.settings`.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WebSettings {
    pub allowed_origins: Vec<String>,
    pub title: String,
    pub greeting: String,
    pub color: String,
    /// Serve the hosted chat page (the shareable link). On unless set to false.
    pub hosted_page: Option<bool>,
}

struct Shop {
    bot_id: Uuid,
    name: String,
    settings: WebSettings,
}

/// Key to shop. Unknown key, non-web bot, paused or draft bot all look the same.
async fn resolve(st: &AppState, key: &str) -> Result<Shop, AppError> {
    let row: Option<(Uuid, String, Value)> = sqlx::query_as(
        "SELECT c.bot_id, b.name, c.settings FROM bot_channels c JOIN bots b ON b.id = c.bot_id
         WHERE c.channel = 'web' AND c.external_id = $1 AND b.status = 'active'",
    )
    .bind(key)
    .fetch_optional(&st.db)
    .await?;
    let (bot_id, name, settings) =
        row.ok_or_else(|| AppError::NotFound("Chat not found".into()))?;
    Ok(Shop {
        bot_id,
        name,
        settings: serde_json::from_value(settings).unwrap_or_default(),
    })
}

/// Browser origin check (ADR 053). No Origin header (non-browser, same-origin GET)
/// passes; limits still apply. Returns the origin to echo in CORS headers.
fn check_origin(
    st: &AppState,
    shop: &Shop,
    headers: &HeaderMap,
) -> Result<Option<String>, AppError> {
    let Some(origin) = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()) else {
        return Ok(None);
    };
    let origin = origin.trim_end_matches('/');
    let hosted = origin == st.cfg.public_base_url && shop.settings.hosted_page != Some(false);
    if hosted || shop.settings.allowed_origins.iter().any(|o| o == origin) {
        Ok(Some(origin.to_string()))
    } else {
        Err(AppError::Forbidden(
            "This site is not allowed to use this chat".into(),
        ))
    }
}

fn cors(origin: &Option<String>) -> HeaderMap {
    let mut h = HeaderMap::new();
    if let Some(o) = origin {
        if let Ok(v) = HeaderValue::from_str(o) {
            h.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, v);
            h.insert(header::VARY, HeaderValue::from_static("Origin"));
        }
    }
    h
}

fn client_ip(st: &AppState, headers: &HeaderMap) -> String {
    HeaderName::from_bytes(st.cfg.client_ip_header.as_bytes())
        .ok()
        .and_then(|n| headers.get(n))
        .and_then(|v| v.to_str().ok())
        .map(|s| s.trim().chars().take(64).collect())
        .unwrap_or_else(|| "unknown".into())
}

fn limit(st: &AppState, key: String, max: u32, window: Duration) -> Result<(), AppError> {
    st.web_limiter.hit(&key, max, window).map_err(|secs| {
        AppError::TooMany(format!("Too many requests. Try again in {secs} seconds."))
    })
}

/// Bearer token to this shop's session id. A token from another shop never matches.
async fn session_of(st: &AppState, shop: &Shop, headers: &HeaderMap) -> Result<Uuid, AppError> {
    let token = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .filter(|t| t.len() <= 128)
        .ok_or(AppError::Unauthorized)?;
    let row: Option<(Uuid,)> =
        sqlx::query_as("SELECT id FROM web_sessions WHERE token_hash = $1 AND bot_id = $2")
            .bind(sha256_hex(token))
            .bind(shop.bot_id)
            .fetch_optional(&st.db)
            .await?;
    row.map(|r| r.0).ok_or(AppError::Unauthorized)
}

fn with_cors(origin: &Option<String>, status: StatusCode, body: Value) -> Response {
    (status, cors(origin), Json(body)).into_response()
}

async fn preflight(
    State(st): State<AppState>,
    Path(key): Path<String>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    limit(&st, format!("pf:{}", client_ip(&st, &headers)), 120, MINUTE)?;
    let shop = resolve(&st, &key).await?;
    let origin = check_origin(&st, &shop, &headers)?;
    let mut h = cors(&origin);
    h.insert(
        header::ACCESS_CONTROL_ALLOW_METHODS,
        HeaderValue::from_static("GET, POST, OPTIONS"),
    );
    h.insert(
        header::ACCESS_CONTROL_ALLOW_HEADERS,
        HeaderValue::from_static("authorization, content-type"),
    );
    h.insert(
        header::ACCESS_CONTROL_MAX_AGE,
        HeaderValue::from_static("600"),
    );
    Ok((StatusCode::NO_CONTENT, h).into_response())
}

async fn widget_js() -> Response {
    (
        [
            (
                header::CONTENT_TYPE,
                "application/javascript; charset=utf-8",
            ),
            (header::CACHE_CONTROL, "public, max-age=3600"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        WIDGET_JS,
    )
        .into_response()
}

async fn config(
    State(st): State<AppState>,
    Path(key): Path<String>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    limit(
        &st,
        format!("cfg:{}", client_ip(&st, &headers)),
        120,
        MINUTE,
    )?;
    let shop = resolve(&st, &key).await?;
    let origin = check_origin(&st, &shop, &headers)?;
    let s = &shop.settings;
    let title = if s.title.is_empty() {
        &shop.name
    } else {
        &s.title
    };
    Ok(with_cors(
        &origin,
        StatusCode::OK,
        json!({
            "title": title,
            "greeting": if s.greeting.is_empty() { "Hi! How can we help you today?" } else { &s.greeting },
            "color": if s.color.is_empty() { "#2563eb" } else { &s.color },
        }),
    ))
}

async fn new_session(
    State(st): State<AppState>,
    Path(key): Path<String>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let shop = resolve(&st, &key).await?;
    let origin = check_origin(&st, &shop, &headers)?;
    limit(&st, format!("ns-ip:{}", client_ip(&st, &headers)), 10, HOUR)?;
    limit(&st, format!("ns-shop:{}", shop.bot_id), 300, HOUR)?;
    let (id, token) = (Uuid::new_v4(), random_token());
    sqlx::query("INSERT INTO web_sessions (id, bot_id, token_hash) VALUES ($1, $2, $3)")
        .bind(id)
        .bind(shop.bot_id)
        .bind(sha256_hex(&token))
        .execute(&st.db)
        .await?;
    Ok(with_cors(
        &origin,
        StatusCode::CREATED,
        json!({ "token": token, "sessionId": id }),
    ))
}

#[derive(Deserialize)]
struct SendBody {
    text: String,
}

async fn send(
    State(st): State<AppState>,
    Path(key): Path<String>,
    headers: HeaderMap,
    Json(b): Json<SendBody>,
) -> Result<Response, AppError> {
    let shop = resolve(&st, &key).await?;
    let origin = check_origin(&st, &shop, &headers)?;
    let session = session_of(&st, &shop, &headers).await?;
    let ip = client_ip(&st, &headers);
    limit(&st, format!("msg-s:{session}"), 15, MINUTE)?;
    limit(&st, format!("msg-ip:{ip}"), 60, MINUTE)?;
    limit(&st, format!("msg-shop:{}", shop.bot_id), 600, HOUR)?;

    let text = b.text.trim();
    if text.is_empty() || text.chars().count() > MAX_TEXT_CHARS {
        return Err(AppError::BadRequest(format!(
            "Message must be 1 to {MAX_TEXT_CHARS} characters"
        )));
    }

    // Queue caps: one visitor cannot stack up work, one shop cannot starve the dispatcher.
    let (unanswered,): (i64,) = sqlx::query_as(
        "SELECT count(*) FROM web_messages WHERE session_id = $1 AND direction = 'in'
           AND id > COALESCE((SELECT max(id) FROM web_messages WHERE session_id = $1 AND direction = 'out'), 0)",
    )
    .bind(session)
    .fetch_one(&st.db)
    .await?;
    if unanswered >= MAX_UNANSWERED {
        return Err(AppError::TooMany(
            "Please wait for a reply before sending more.".into(),
        ));
    }
    let (pending,): (i64,) = sqlx::query_as(
        "SELECT count(*) FROM inbound_events WHERE bot_id = $1 AND channel = 'web' AND status = 'pending'",
    )
    .bind(shop.bot_id)
    .fetch_one(&st.db)
    .await?;
    if pending >= MAX_PENDING_PER_SHOP {
        return Err(AppError::BadGateway(
            "This chat is busy right now. Please try again shortly.".into(),
        ));
    }

    let (id,): (i64,) = sqlx::query_as(
        "INSERT INTO web_messages (session_id, direction, text) VALUES ($1, 'in', $2) RETURNING id",
    )
    .bind(session)
    .bind(text)
    .fetch_one(&st.db)
    .await?;
    let msg = Message {
        channel: "web".into(),
        event_id: id.to_string(),
        message_id: id.to_string(),
        conversation_id: session.to_string(),
        sender: Sender {
            id: session.to_string(),
            name: None,
            username: None,
        },
        kind: MessageKind::Text,
        text: Some(text.to_string()),
        media: None,
        sent_at: Some(Utc::now()),
    };
    enqueue_event(&st, shop.bot_id, "web", &msg).await?;
    Ok(with_cors(
        &origin,
        StatusCode::ACCEPTED,
        json!({ "id": id }),
    ))
}

#[derive(Deserialize)]
struct PollQuery {
    after: Option<i64>,
}

#[derive(sqlx::FromRow, Serialize)]
struct MsgRow {
    id: i64,
    direction: String,
    text: String,
}

async fn poll(
    State(st): State<AppState>,
    Path(key): Path<String>,
    Query(q): Query<PollQuery>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let shop = resolve(&st, &key).await?;
    let origin = check_origin(&st, &shop, &headers)?;
    let session = session_of(&st, &shop, &headers).await?;
    limit(&st, format!("poll-s:{session}"), 40, MINUTE)?;

    let msgs: Vec<MsgRow> = sqlx::query_as(
        "SELECT id, direction, text FROM web_messages WHERE session_id = $1 AND id > $2 ORDER BY id LIMIT 100",
    )
    .bind(session)
    .bind(q.after.unwrap_or(0))
    .fetch_all(&st.db)
    .await?;
    // "delayed"/"failed" only while the latest visitor message has no reply (ADR 052 failure modes).
    let state: Option<(String, i32)> = sqlx::query_as(
        "SELECT e.status, e.attempts FROM inbound_events e
         WHERE e.bot_id = $1 AND e.channel = 'web' AND e.event_id = (
             SELECT max(id)::text FROM web_messages WHERE session_id = $2 AND direction = 'in'
               AND id > COALESCE((SELECT max(id) FROM web_messages WHERE session_id = $2 AND direction = 'out'), 0))",
    )
    .bind(shop.bot_id)
    .bind(session)
    .fetch_optional(&st.db)
    .await?;
    let state = match state {
        Some((s, _)) if s == "failed" => "failed",
        Some((s, a)) if s == "pending" && a >= 2 => "delayed",
        _ => "ok",
    };
    sqlx::query(
        "UPDATE web_sessions SET last_seen_at = now() WHERE id = $1 AND last_seen_at < now() - interval '10 minutes'",
    )
    .bind(session)
    .execute(&st.db)
    .await?;
    Ok(with_cors(
        &origin,
        StatusCode::OK,
        json!({ "messages": msgs, "state": state }),
    ))
}

/// The shareable chat link: a minimal page that runs the same widget full screen.
async fn chat_page(
    State(st): State<AppState>,
    Path(key): Path<String>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    limit(
        &st,
        format!("page:{}", client_ip(&st, &headers)),
        60,
        MINUTE,
    )?;
    let shop = resolve(&st, &key).await?;
    if shop.settings.hosted_page == Some(false) {
        return Err(AppError::NotFound("Chat not found".into()));
    }
    // `key` matched a stored shop key, so it is [A-Za-z0-9_-] only; escaped anyway.
    let safe: String = key
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    let html = format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>Chat</title>\
<style>html,body{{margin:0;height:100%;background:#f4f4f5}}</style></head><body>\
<script src=\"/web/v1/widget.js\" data-key=\"{safe}\" data-mode=\"page\"></script></body></html>"
    );
    Ok((
        [
            (header::CONTENT_TYPE, "text/html; charset=utf-8"),
            (header::CONTENT_SECURITY_POLICY, "default-src 'none'; script-src 'self'; style-src 'unsafe-inline'; connect-src 'self'; frame-ancestors 'none'"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (header::REFERRER_POLICY, "no-referrer"),
        ],
        html,
    )
        .into_response())
}
