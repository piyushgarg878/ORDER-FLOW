//! In-memory fixed-window rate limiter (ADR 055). Per process, which matches the
//! single backend instance (ADR 034); ADR 025 names the shared-store exit.

use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

/// Hard cap on tracked keys so a flood of random keys cannot grow memory.
const MAX_KEYS: usize = 50_000;
const SWEEP_AT: usize = 10_000;

#[derive(Default)]
pub struct RateLimiter {
    // key -> (count, window end)
    inner: Mutex<HashMap<String, (u32, Instant)>>,
}

impl RateLimiter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Count one hit for `key`. `Err(secs)` means over the limit; retry after `secs`.
    pub fn hit(&self, key: &str, max: u32, window: Duration) -> Result<(), u64> {
        let now = Instant::now();
        let mut m = self.inner.lock().unwrap();
        if m.len() >= SWEEP_AT {
            m.retain(|_, (_, end)| *end > now);
        }
        if !m.contains_key(key) && m.len() >= MAX_KEYS {
            return Err(window.as_secs().max(1));
        }
        let e = m.entry(key.to_string()).or_insert((0, now + window));
        if e.1 <= now {
            *e = (0, now + window);
        }
        if e.0 >= max {
            return Err(e.1.saturating_duration_since(now).as_secs().max(1));
        }
        e.0 += 1;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_after_max_and_isolates_keys() {
        let l = RateLimiter::new();
        let w = Duration::from_secs(60);
        for _ in 0..3 {
            assert!(l.hit("a", 3, w).is_ok());
        }
        assert!(l.hit("a", 3, w).is_err());
        assert!(l.hit("b", 3, w).is_ok());
    }

    #[test]
    fn window_resets() {
        let l = RateLimiter::new();
        let w = Duration::from_millis(30);
        assert!(l.hit("a", 1, w).is_ok());
        assert!(l.hit("a", 1, w).is_err());
        std::thread::sleep(Duration::from_millis(40));
        assert!(l.hit("a", 1, w).is_ok());
    }
}
