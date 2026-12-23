# rachis-ratelimit

Rate limits for Rust web backends, counted in memory or in Redis. It works with any framework.

## Feature flags

Nothing is on by default. The in-memory limiter is always there.

| Feature | What it adds |
| --- | --- |
| `api` | Turns `RateLimited` into a 429 `rachis_api::ApiError` with `Retry-After`, so `?` works in handlers |
| `redis` | `RedisRateLimiter`, which shares one count between all your servers |

```toml
rachis-ratelimit = { version = "0.5", features = ["api", "redis"] }
```

## How it works

1. Pick a backend at startup and keep it in your app state as `Arc<dyn RateLimiter>`.
2. Name what you are counting with a key, such as `login:ip:203.0.113.9`.
3. Call `enforce` with every limit that applies. The first one exceeded stops the request.

```rust,no_run
use std::sync::Arc;
use std::time::Duration;

use rachis_api::ApiError;
use rachis_ratelimit::{Limit, MemoryRateLimiter, RateLimiter, RedisRateLimiter, enforce};

async fn choose_limiter(redis_url: Option<&str>) -> Result<Arc<dyn RateLimiter>, Box<dyn std::error::Error>> {
    return match redis_url {
        Some(url) => Ok(Arc::new(RedisRateLimiter::connect(url).await?)),
        None => Ok(Arc::new(MemoryRateLimiter::default())),
    };
}

async fn check_login_attempts(limiter: &dyn RateLimiter, ip: &str, email: &str) -> Result<(), ApiError> {
    let window = Duration::from_secs(900);
    enforce(
        limiter,
        &[Limit::new(format!("login:ip:{}", ip), 20, window), Limit::new(format!("login:email:{}", email), 5, window)],
    )
    .await?;
    return Ok(());
}
```

## Choosing a backend

| Backend | Use it for |
| --- | --- |
| `MemoryRateLimiter` | Development, tests, and apps that run as one process |
| `RedisRateLimiter` | Two or more servers. Keys start with `rl:` |

With actix-web, build the limiter once outside `HttpServer::new`. A limiter built inside it is created again for every worker, and each keeps its own count.

## Good to know

- **Fixed windows.** A count resets when its window ends, so a caller can use up one window and start the next straight away.
- **It lets requests through when Redis is down,** and logs an error. An outage should not lock everyone out.
- **Do not protect secrets with it alone.** Count wrong one-time codes in your database, where an outage cannot reset or skip them.
- **`Retry-After` is the time left in the window,** rounded up to a whole second.

## Your own backend

```rust
use std::time::Duration;

use rachis_ratelimit::{Hit, RateLimitError, RateLimiter};

struct NoLimits;

#[async_trait::async_trait]
impl RateLimiter for NoLimits {
    async fn hit(&self, _key: &str, window: Duration) -> Result<Hit, RateLimitError> {
        return Ok(Hit { count: 1, resets_in: window });
    }
}
```

`hit` records one request. It returns how many the key has made in the current window, and how long until that window ends.

Part of [rachis](https://github.com/Zunetra/rachis#readme). Licensed under [MIT](https://github.com/Zunetra/rachis/blob/main/LICENSE).
