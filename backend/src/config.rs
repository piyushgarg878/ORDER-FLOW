use anyhow::Context;

/// Runtime configuration, all from environment variables (no secrets in git).
/// Not `Debug` on purpose: it holds secrets.
#[derive(Clone)]
pub struct Config {
    pub database_url: String,
    pub bind_addr: String,
    /// Public HTTPS base URL of this backend, used to build webhook URLs.
    pub public_base_url: String,
    pub token_enc_key: String,
    /// n8n webhook that receives normalized events. Empty disables dispatch.
    pub n8n_webhook_url: Option<String>,
    pub n8n_hmac_secret: String,
    /// Browser origins allowed to make state-changing requests. Empty = no check.
    pub allowed_origins: Vec<String>,
    pub cookie_secure: bool,
    pub telegram_api_base: String,
    /// TEMPORARY dev-only switch (ADR 043): `AUTH_MODE=open` lets any email and password
    /// sign in as one shared dev account. Off unless explicitly set; never set in production.
    pub auth_open: bool,
    /// Header carrying the real client IP behind the Cloudflare Tunnel (ADR 055).
    pub client_ip_header: String,
    /// ORDER-INTAKE-ENGINE's language model (ADR 066). None = off, rules only.
    pub intake: Option<crate::order_intake_engine::IntakeConfig>,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        let req = |k: &str| std::env::var(k).with_context(|| format!("missing env var {k}"));
        let opt = |k: &str| std::env::var(k).ok().filter(|v| !v.trim().is_empty());
        Ok(Self {
            database_url: req("DATABASE_URL")?,
            bind_addr: opt("BIND_ADDR").unwrap_or_else(|| "0.0.0.0:8080".into()),
            public_base_url: req("PUBLIC_BASE_URL")?.trim_end_matches('/').to_string(),
            token_enc_key: req("TOKEN_ENC_KEY")?,
            n8n_webhook_url: opt("N8N_WEBHOOK_URL"),
            n8n_hmac_secret: req("N8N_HMAC_SECRET")?,
            allowed_origins: opt("ALLOWED_ORIGINS")
                .map(|v| {
                    v.split(',')
                        .map(|s| s.trim().trim_end_matches('/').to_string())
                        .collect()
                })
                .unwrap_or_default(),
            cookie_secure: opt("COOKIE_SECURE").map(|v| v != "false").unwrap_or(true),
            telegram_api_base: opt("TELEGRAM_API_BASE")
                .unwrap_or_else(|| "https://api.telegram.org".into()),
            auth_open: opt("AUTH_MODE")
                .map(|v| v.eq_ignore_ascii_case("open"))
                .unwrap_or(false),
            client_ip_header: opt("CLIENT_IP_HEADER")
                .unwrap_or_else(|| "cf-connecting-ip".into())
                .to_ascii_lowercase(),
            intake: crate::order_intake_engine::IntakeConfig::from_env()?,
        })
    }
}
