//! Window counting and the fail-open rule.

use std::time::Duration;

use rachis_ratelimit::{Hit, Limit, MemoryRateLimiter, RateLimitError, RateLimited, RateLimiter, enforce};

struct DownLimiter;

#[async_trait::async_trait]
impl RateLimiter for DownLimiter {
    async fn hit(&self, _key: &str, _window: Duration) -> Result<Hit, RateLimitError> {
        return Err(RateLimitError("connection refused".into()));
    }
}

struct NearlyReset;

#[async_trait::async_trait]
impl RateLimiter for NearlyReset {
    async fn hit(&self, _key: &str, _window: Duration) -> Result<Hit, RateLimitError> {
        return Ok(Hit { count: 6, resets_in: Duration::from_millis(12_200) });
    }
}

#[tokio::test]
async fn memory_window_counts_then_resets() {
    let limiter = MemoryRateLimiter::default();
    let window = Duration::from_millis(50);
    assert_eq!(limiter.hit("k", window).await.unwrap().count, 1);
    assert_eq!(limiter.hit("k", window).await.unwrap().count, 2);
    assert_eq!(limiter.hit("other", window).await.unwrap().count, 1);

    tokio::time::sleep(Duration::from_millis(60)).await;
    assert_eq!(limiter.hit("k", window).await.unwrap().count, 1);
}

#[tokio::test]
async fn enforce_rejects_past_the_limit() {
    let limiter = MemoryRateLimiter::default();
    let limits = [Limit::new("login:ip:1", 2, Duration::from_secs(900))];
    assert!(enforce(&limiter, &limits).await.is_ok());
    assert!(enforce(&limiter, &limits).await.is_ok());
    assert_eq!(enforce(&limiter, &limits).await, Err(RateLimited { retry_after_secs: 900 }));
}

#[tokio::test]
async fn the_wait_is_the_time_left_rounded_up() {
    let limits = [Limit::new("login:ip:1", 5, Duration::from_secs(900))];
    assert_eq!(enforce(&NearlyReset, &limits).await, Err(RateLimited { retry_after_secs: 13 }));
}

#[tokio::test]
async fn the_time_left_shrinks_and_never_restarts_with_a_hit() {
    let limiter = MemoryRateLimiter::default();
    let window = Duration::from_secs(60);
    let first = limiter.hit("k", window).await.unwrap();
    tokio::time::sleep(Duration::from_millis(20)).await;
    let second = limiter.hit("k", window).await.unwrap();
    assert!(second.resets_in <= first.resets_in - Duration::from_millis(20), "{:?} then {:?}", first, second);
}

#[tokio::test]
async fn enforce_fails_open_when_the_backend_is_down() {
    let limits = [Limit::new("login:ip:1", 0, Duration::from_secs(60))];
    assert!(enforce(&DownLimiter, &limits).await.is_ok());
}

#[cfg(feature = "api")]
#[test]
fn rate_limited_becomes_a_429() {
    let err: rachis_api::ApiError = RateLimited { retry_after_secs: 60 }.into();
    assert_eq!(err.status_code(), 429);
}
