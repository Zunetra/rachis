<h3 align="center">v0.3.0: actix-web support</h3>

## Install

```toml
[dependencies]
# actix-web
rachis = { version = "0.3", features = ["actix", "full", "server"] }

# axum
rachis = { version = "0.3", features = ["axum", "full", "server"] }
```

## What is new

- **Handlers:** return `ApiError`, `ApiEnvelope`, `ApiResponse` and `ApiRedirect` straight from actix-web handlers.
- **One middleware:** `protect` adds request ids, tracing, CORS, JSON framework errors, timeouts, body limits per route and security headers.
- **Extractors:** `extractors` gives actix's own JSON, form, path and query errors the shared shape. `ClientIp`, `ClientType` and `IdempotencyKey` work as handler arguments.
- **Guides:** every crate has a full guide on crates.io and docs.rs, with examples that are compiled on every test run.
- **Same behaviour:** both frameworks send the same JSON, codes and headers, and the same cases are tested on each.

## Using it well

- Register each path once with `web::resource`, so a wrong method answers 405. actix's `.route(..)` shortcut answers 404.
- Wrap the app with `protect` last, so it runs outermost.
- In tests, use `test::try_call_service`. A timeout, or an error from an inner middleware, arrives as an `Err` whose `error_response` is the finished answer.

## Upgrading from 0.2

**Every app must change its dependency line.** Nothing is on by default any more, so list your framework and every module you use. The code stays the same.

| 0.2 | 0.3 |
| --- | --- |
| `rachis = "0.2"` | `features = ["axum"]` |
| `features = ["full"]` | `features = ["axum", "full"]` |
| `features = ["server"]` | `features = ["axum", "server"]` |
| `rachis-crypto = "0.2"` or `rachis-ratelimit = "0.2"`, used directly | `features = ["api"]` |

Full list: [CHANGELOG.md](https://github.com/Zunetra/rachis/blob/main/CHANGELOG.md).
