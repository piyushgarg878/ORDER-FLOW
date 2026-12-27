mod auth_routes;
mod bots;
mod catalog;
mod health;
mod intake_route;
mod internal;
mod orders;
mod orders_admin;
mod web;
mod web_admin;
mod webhooks;

use axum::{
    extract::{Request, State},
    http::{header, Method},
    middleware::{self, Next},
    response::Response,
    routing::{get, post},
    Router,
};
use tower_http::trace::TraceLayer;

use crate::{error::AppError, state::AppState};

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health::health))
        .route("/auth/mode", get(auth_routes::mode))
        .route("/auth/login", post(auth_routes::login))
        .route("/auth/logout", post(auth_routes::logout))
        .route("/me", get(auth_routes::me))
        .route("/bot-types", get(bots::list_types))
        .route("/bots", get(bots::list).post(bots::create))
        .route("/bots/{id}", get(bots::get))
        .route("/bots/{id}/telegram/link", post(bots::telegram_link))
        .route("/bots/{id}/telegram/token", post(bots::telegram_token))
        .route(
            "/bots/{id}/web",
            get(web_admin::get)
                .post(web_admin::create)
                .patch(web_admin::update),
        )
        .route("/bots/{id}/web/rotate-key", post(web_admin::rotate))
        .route(
            "/bots/{id}/products",
            get(catalog::list).post(catalog::create),
        )
        .route(
            "/bots/{id}/products/{pid}",
            axum::routing::patch(catalog::patch),
        )
        .route("/bots/{id}/owner-code", post(catalog::owner_code))
        .route("/bots/{id}/owners", get(orders_admin::list_owners))
        .route("/bots/{id}/orders", get(orders_admin::list_orders))
        .route("/bots/{id}/intake-parses", get(intake_route::list))
        .merge(web::router())
        .route("/webhooks/{channel}", post(webhooks::inbound))
        .route("/internal/send", post(internal::send))
        .route("/internal/context", post(orders::context))
        .route("/internal/intake/parse", post(intake_route::parse))
        .route("/internal/orders", post(orders::create))
        .route("/internal/orders/decide", post(orders::decide))
        .route("/internal/owner/claim", post(orders::claim))
        .layer(middleware::from_fn_with_state(state.clone(), origin_check))
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

/// CSRF defence for cookie auth (ADR 020): state-changing browser requests must
/// come from an allowed origin. Server-to-server calls (webhooks, n8n) carry no
/// Origin header and are authenticated by their own secrets.
async fn origin_check(
    State(st): State<AppState>,
    req: Request,
    next: Next,
) -> Result<Response, AppError> {
    let unsafe_method = !matches!(*req.method(), Method::GET | Method::HEAD | Method::OPTIONS);
    // The public chat endpoints check the origin per shop themselves (ADR 053).
    let public_chat = req.uri().path().starts_with("/web/v1/");
    if unsafe_method && !public_chat && !st.cfg.allowed_origins.is_empty() {
        if let Some(origin) = req
            .headers()
            .get(header::ORIGIN)
            .and_then(|v| v.to_str().ok())
        {
            if !st.cfg.allowed_origins.iter().any(|o| o == origin) {
                return Err(AppError::Forbidden("Origin not allowed".into()));
            }
        }
    }
    Ok(next.run(req).await)
}
