# rachis

The shared backbone for Rust web backends, for actix-web and axum.

It gives every service the same responses, errors, limits and security headers, plus tokens, rate limits, background jobs, and email, SMS, payment and storage providers. You keep your framework, your state, your database and your own rules about who may do what.

## Feature flags

**Nothing is on by default.** Pick a framework, then add what you use.

| Feature | What it adds |
| --- | --- |
| `actix` | `rachis::api` and `rachis::http` for actix-web |
| `axum` | `rachis::api` and `rachis::http` for axum |
| `server` | `init_tracing` and `shutdown_signal`, plus `serve` and `serve_until` with `axum` |
| `crypto` | `rachis::crypto`: password hashing and random tokens |
| `jwt`, `webhook`, `totp`, `seal` | JWTs, webhook signatures, authenticator codes and encryption. Each turns on `crypto` |
| `ratelimit` | `rachis::ratelimit` |
| `redis` | `RedisRateLimiter`, and `ratelimit` |
| `providers` | `rachis::providers`: the traits and development versions |
| `mailtrap`, `termii`, `paystack`, `r2`, `local` | The provider of that name, and `providers` |
| `pg` | `rachis::pg`: background jobs and idempotency keys |
| `full` | `api`, `http`, `crypto`, `ratelimit` and `providers`. No framework, and no database driver |
| `sqlx` | Gives each database error the right status, so `?` works on them. Adds `DbError` and `DbResultExt` |
| `argon2` | Turns `argon2` errors into a 500, so `?` works on them. `jwt` does the same for `jsonwebtoken` |
| `openapi` | `utoipa::ToSchema` on the response and page types |
| `api`, `http` | Those two without a framework, for writing your own adapter |

## actix-web

```toml
[dependencies]
actix-web = "4"
rachis = { version = "0.5", features = ["actix", "server"] }
```

```rust,no_run
use std::time::Duration;

use actix_web::{App, HttpServer, web};
use rachis::api::{ApiEnvelope, ApiError};
use rachis::http::actix::{extractors, protect};
use rachis::http::{HttpConfig, RouteLimits, init_tracing};

async fn show_student(id: web::Path<u32>) -> Result<ApiEnvelope<String>, ApiError> {
    if *id != 1 {
        return Err(ApiError::not_found_with_code("No such student.", "STUDENT_NOT_FOUND"));
    }
    return Ok(ApiEnvelope::ok("Student found.", "Ada".to_string()));
}

async fn receive_scan(scan: web::Bytes) -> ApiEnvelope<usize> {
    return ApiEnvelope::ok("Scan received.", scan.len());
}

fn configure_routes(service: &mut web::ServiceConfig) {
    service
        .service(web::resource("/students/{id}").route(web::get().to(show_student)))
        .service(web::resource("/scans").route(web::post().to(receive_scan)));
}

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    init_tracing("info", false);

    // 1 MB and 30 seconds everywhere, except scans.
    let config = HttpConfig::new(1024 * 1024, Duration::from_secs(30))
        .route_limits(RouteLimits::new("/scans", 25 * 1024 * 1024, Duration::from_secs(120)));

    return HttpServer::new(move || {
        App::new()
            .configure(extractors(&config)) // actix's own errors, in the shared shape
            .configure(configure_routes)
            .wrap(protect(&config)) // last, so it runs outermost
    })
    .bind(("127.0.0.1", 3000))?
    .run()
    .await;
}
```

## axum

```toml
[dependencies]
axum = "0.8"
tokio = { version = "1", features = ["full"] }
rachis = { version = "0.5", features = ["axum", "server"] }
```

```rust,no_run
use std::time::Duration;

use axum::Router;
use axum::body::Bytes;
use axum::extract::Path;
use axum::routing::{get, post};
use rachis::api::{ApiEnvelope, ApiError};
use rachis::http::{HttpConfig, RouteLimits, apply, init_tracing, serve};

async fn show_student(Path(id): Path<u32>) -> Result<ApiEnvelope<String>, ApiError> {
    if id != 1 {
        return Err(ApiError::not_found_with_code("No such student.", "STUDENT_NOT_FOUND"));
    }
    return Ok(ApiEnvelope::ok("Student found.", "Ada".to_string()));
}

async fn receive_scan(scan: Bytes) -> ApiEnvelope<usize> {
    return ApiEnvelope::ok("Scan received.", scan.len());
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    init_tracing("info", false);

    // 1 MB and 30 seconds everywhere, except scans.
    let config = HttpConfig::new(1024 * 1024, Duration::from_secs(30))
        .route_limits(RouteLimits::new("/scans", 25 * 1024 * 1024, Duration::from_secs(120)));

    let routes = Router::new().route("/students/{id}", get(show_student)).route("/scans", post(receive_scan));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000").await?;
    return serve(listener, apply(routes, &config)).await; // finishes running requests on SIGTERM
}
```

## What clients see

```json
{ "message": "Student found.", "data": "Ada", "success": true }
```

```json
{ "message": "No such student.", "success": false, "code": "STUDENT_NOT_FOUND" }
```

Unknown routes, wrong methods, timeouts, oversized bodies and unreadable JSON all come back in the second shape.

## Tour

`cargo run -p rachis --example tour` opens a terminal tour of the crates: each one's features, when to use it, and its docs. Press `?` for the keys. Run it with `--list` to print the crates without a terminal, or `--no-intro` to skip the opening.

## Guides

Each module is also its own crate, with a full guide:

| Module | Guide |
| --- | --- |
| `rachis::api` | [Errors, responses and pages](https://docs.rs/rachis-api) |
| `rachis::http` | [Middleware, limits, cookies and startup](https://docs.rs/rachis-http) |
| `rachis::crypto` | [Passwords, tokens, JWTs, webhooks, authenticator codes and encryption](https://docs.rs/rachis-crypto) |
| `rachis::ratelimit` | [Rate limits](https://docs.rs/rachis-ratelimit) |
| `rachis::providers` | [Email, SMS, payments and files](https://docs.rs/rachis-providers) |
| `rachis::pg` | [Background jobs and idempotency keys](https://docs.rs/rachis-pg) |

The [repository](https://github.com/Zunetra/rachis#readme) has the error code reference, the architecture and the changelog. Licensed under [MIT](https://github.com/Zunetra/rachis/blob/main/LICENSE).
