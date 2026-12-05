# rachis-ratelimit

Rate limiting for Rust web services, with in-memory and Redis backends.

- `RateLimiter` trait with `MemoryRateLimiter`, and `RedisRateLimiter` behind the `redis` feature.
- `enforce`: checks several `Limit`s at once and fails open when the backend is down.

Feature `api` (default) converts `RateLimited` into a 429 `ApiError` with `Retry-After`.

See the [repository README](https://github.com/Zunetra/rachis#readme) for the full picture. Licensed under [MIT](https://github.com/Zunetra/rachis/blob/main/LICENSE).
