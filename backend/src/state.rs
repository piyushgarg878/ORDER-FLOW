use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use sqlx::PgPool;
use tokio::sync::Notify;

use crate::{channel::Registry, config::Config, crypto::Vault};

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub cfg: Arc<Config>,
    pub vault: Vault,
    pub channels: Registry,
    pub http: reqwest::Client,
    pub intake: Arc<crate::order_intake_engine::IntakeEngine>,
    /// Wakes the dispatcher when a webhook stores a new event.
    pub wake: Arc<Notify>,
    pub login_limiter: Arc<LoginLimiter>,
    /// Public web chat limits (ADR 055).
    pub web_limiter: Arc<crate::limits::RateLimiter>,
    /// Hash verified for unknown emails so response time does not reveal them.
    pub dummy_hash: Arc<String>,
}

/// In-memory login throttle: 5 failures per email per 15 minutes. Per process,
/// which is enough for one backend instance (ADR 025 covers the Redis exit).
pub struct LoginLimiter {
    inner: Mutex<HashMap<String, (u32, Instant)>>,
}

impl LoginLimiter {
    const MAX: u32 = 5;
    const WINDOW: Duration = Duration::from_secs(15 * 60);

    pub fn new() -> Self {
        Self {
            inner: Mutex::new(HashMap::new()),
        }
    }
    pub fn blocked(&self, key: &str) -> bool {
        let mut m = self.inner.lock().unwrap();
        match m.get(key) {
            Some((n, at)) if at.elapsed() < Self::WINDOW => *n >= Self::MAX,
            Some(_) => {
                m.remove(key);
                false
            }
            None => false,
        }
    }
    pub fn fail(&self, key: &str) {
        let mut m = self.inner.lock().unwrap();
        let e = m.entry(key.to_string()).or_insert((0, Instant::now()));
        if e.1.elapsed() >= Self::WINDOW {
            *e = (0, Instant::now());
        }
        e.0 += 1;
    }
    pub fn clear(&self, key: &str) {
        self.inner.lock().unwrap().remove(key);
    }
}

impl Default for LoginLimiter {
    fn default() -> Self {
        Self::new()
    }
}
