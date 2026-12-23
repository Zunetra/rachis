//! Rate limiting for Rust web services, with in-memory and Redis backends.
//!
//! A fixed-window counter behind the [`RateLimiter`] trait: [`MemoryRateLimiter`] for
//! development and tests, `RedisRateLimiter` (feature `redis`) so every instance shares
//! one count in production. [`enforce`] checks a set of [`Limit`]s in one call.
// The README is the guide. Including it here puts it on docs.rs and compiles its examples as doctests.
#![cfg_attr(all(feature = "api", feature = "redis"), doc = include_str!("../README.md"))]

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

// === RateLimiter

/// A backend that counts hits per key within a window.
#[async_trait::async_trait]
pub trait RateLimiter: Send + Sync {
    /// Records one hit and returns the key's count in the current window, and when that window ends.
    async fn hit(&self, key: &str, window: Duration) -> Result<Hit, RateLimitError>;
}

/// Where a key stands after a hit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hit {
    /// Hits in the current window, including this one.
    pub count: u64,
    /// Time left until the window ends and the count starts again.
    pub resets_in: Duration,
}

/// The backend could not be reached or answered badly.
#[derive(Debug, thiserror::Error)]
#[error("rate limiter unavailable: {0}")]
pub struct RateLimitError(pub String);

/// At most `max` hits per `key` within `window`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Limit {
    /// What is being counted, such as `login:ip:203.0.113.9`.
    pub key: String,
    /// Hits allowed in one window.
    pub max: u64,
    /// The window's length.
    pub window: Duration,
}

impl Limit {
    /// A limit of `max` hits per `window`.
    pub fn new(key: impl Into<String>, max: u64, window: Duration) -> Self {
        return Limit { key: key.into(), max, window };
    }
}

/// A limit was exceeded; retry after `retry_after_secs`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("rate limited, retry after {retry_after_secs}s")]
pub struct RateLimited {
    /// Seconds until the window that was exceeded ends, rounded up.
    pub retry_after_secs: u64,
}

#[cfg(feature = "api")]
impl From<RateLimited> for rachis_api::ApiError {
    fn from(err: RateLimited) -> Self {
        return rachis_api::ApiError::too_many_requests(Some(err.retry_after_secs));
    }
}

/// Records a hit against every limit and fails on the first one exceeded.
///
/// A backend failure is logged and the request allowed: an unreachable Redis must not
/// lock everyone out. Bounds that protect secrets, such as OTP attempt counts, belong
/// in the database, not here.
pub async fn enforce(limiter: &dyn RateLimiter, limits: &[Limit]) -> Result<(), RateLimited> {
    for limit in limits {
        match limiter.hit(&limit.key, limit.window).await {
            Ok(hit) if hit.count > limit.max => {
                return Err(RateLimited { retry_after_secs: whole_seconds(hit.resets_in) });
            }
            Ok(_) => {}
            Err(err) => tracing::error!(error = %err, key = %limit.key, "Rate limiter unavailable, allowing request"),
        }
    }
    return Ok(());
}

// Rounded up, because a client that comes back a moment early is refused again.
fn whole_seconds(wait: Duration) -> u64 {
    return (wait.as_secs() + u64::from(wait.subsec_nanos() > 0)).max(1);
}

// === MemoryRateLimiter

// Expired windows are pruned once the map grows past this many keys.
const MEMORY_PRUNE_THRESHOLD: usize = 10_000;

/// In-process counter for development and tests. Each instance counts on its own.
#[derive(Debug, Default)]
pub struct MemoryRateLimiter {
    windows: Mutex<HashMap<String, (u64, Instant, Duration)>>,
}

#[async_trait::async_trait]
impl RateLimiter for MemoryRateLimiter {
    async fn hit(&self, key: &str, window: Duration) -> Result<Hit, RateLimitError> {
        let now = Instant::now();
        let mut windows = self.windows.lock().map_err(|_| RateLimitError("lock poisoned".to_string()))?;

        if windows.len() > MEMORY_PRUNE_THRESHOLD {
            windows.retain(|_, (_, started, span)| now.duration_since(*started) < *span);
        }

        let entry = windows.entry(key.to_string()).or_insert((0, now, window));
        if now.duration_since(entry.1) >= entry.2 {
            *entry = (0, now, window);
        }
        entry.0 += 1;
        return Ok(Hit { count: entry.0, resets_in: entry.2.saturating_sub(now.duration_since(entry.1)) });
    }
}

// === RedisRateLimiter

#[cfg(feature = "redis")]
pub use redis_backend::RedisRateLimiter;

#[cfg(feature = "redis")]
mod redis_backend {
    use std::time::Duration;

    use redis::aio::ConnectionManager;

    use super::{Hit, RateLimitError, RateLimiter};

    /// Shared counter in Redis, so every instance sees the same count. Keys are prefixed `rl:`.
    #[derive(Clone)]
    pub struct RedisRateLimiter {
        conn: ConnectionManager,
    }

    impl RedisRateLimiter {
        /// Connects to Redis at `url`, such as `redis://127.0.0.1:6379`.
        pub async fn connect(url: &str) -> Result<Self, redis::RedisError> {
            let client = redis::Client::open(url)?;
            let conn = ConnectionManager::new(client).await?;
            return Ok(RedisRateLimiter { conn });
        }
    }

    #[async_trait::async_trait]
    impl RateLimiter for RedisRateLimiter {
        async fn hit(&self, key: &str, window: Duration) -> Result<Hit, RateLimitError> {
            let mut conn = self.conn.clone();
            let key = format!("rl:{}", key);

            // SET NX EX starts the window only on the first hit, so INCR never extends it.
            let (_, count, millis_left): (Option<String>, u64, i64) = redis::pipe()
                .atomic()
                .cmd("SET")
                .arg(&key)
                .arg(0)
                .arg("NX")
                .arg("EX")
                .arg(window.as_secs().max(1))
                .cmd("INCR")
                .arg(&key)
                .cmd("PTTL")
                .arg(&key)
                .query_async(&mut conn)
                .await
                .map_err(|err| RateLimitError(err.to_string()))?;
            let resets_in = u64::try_from(millis_left).map(Duration::from_millis).unwrap_or(window);
            return Ok(Hit { count, resets_in });
        }
    }
}
