# rachis

The shared backbone for Rust web backends. Re-exports the rachis crates behind features.

| Feature | Adds |
| --- | --- |
| `api` (default) | `rachis::api`: errors, success and redirect responses |
| `http` (default) | `rachis::http`: middleware stack, extractors, cookies |
| `crypto` | `rachis::crypto`: hashing, tokens, codes |
| `ratelimit` | `rachis::ratelimit`: rate limiter and backends |
| `providers` | `rachis::providers`: email, SMS, payment and storage |
| `pg` | `rachis::pg`: background jobs and idempotency keys on Postgres |
| `axum` (default) | the axum adapter for `api` and `http`; turn off for the framework-free core |
| `full` | everything above except `pg` |

Pass-through features: `sqlx`, `argon2`, `jwt`, `webhook`, `totp`, `seal`, `server`, `openapi`, `redis`, `mailtrap`, `termii`, `paystack`, `r2`, `local`.

See the [repository README](https://github.com/Zunetra/rachis#readme) for the full picture. Licensed under [MIT](https://github.com/Zunetra/rachis/blob/main/LICENSE).
