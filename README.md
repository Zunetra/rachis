<h1 align="center">rachis</h1>

<h3 align="center">The shared backbone for Rust web backends.</h3>

<p align="center">
  Error shape · Response envelope · Middleware · Crypto helpers · Rate limiting · Providers<br/>
  <b>A Cargo workspace of small crates that keep every backend's conventions in one place.</b>
</p>

<p align="center">
  <a href="https://github.com/Zunetra/rachis/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/Zunetra/rachis/actions/workflows/ci.yml/badge.svg"/></a>
  <a href="./LICENSE"><img alt="MIT License" src="https://img.shields.io/badge/license-MIT-blue.svg"/></a>
  <img alt="MSRV 1.88" src="https://img.shields.io/badge/rustc-1.88%2B-orange.svg"/>
  <img alt="Edition 2024" src="https://img.shields.io/badge/edition-2024-dea584.svg"/>
</p>

---

## 🌾 What rachis is

A rachis is the spine of a grain head, the axis every grain hangs from. This repository plays that role for Rust web backends: the conventions every service shares (one error shape, one response envelope, the same middleware, hashing, rate limiting and provider adapters) live here once, instead of being copied into each project and drifting.

It started inside Zunetra, where the drift was already real. Klassivox answers errors with `{ message, success, code?, data? }` while Amanu answers with `{ error }`, so a client written for one cannot read the other.

**Status: 0.2.0.** [CHANGELOG.md](CHANGELOG.md) lists what changed since 0.1.0, including the breaking parts. No product runs on it yet: Klassivox, Atlas, Ofin and Amanu each still have their own copies. The order they move in is in [docs/ADOPTION.md](docs/ADOPTION.md).

## 🔌 Framework support

| Framework | Status |
| --- | --- |
| axum | Supported, through the default `axum` feature |
| actix-web | Next, as an `actix` feature on the same core |

The core of `rachis-api` and `rachis-http` has no framework dependency, so actix-web support means adding a second adapter (`ResponseError` and `Responder` impls, an actix middleware set, `FromRequest` extractors) rather than rewriting anything. The aim is the same wire shapes and the same tests passing under both frameworks.

## 📦 Crates

| Crate | What it gives you |
| --- | --- |
| `rachis` | Umbrella: re-exports the rest behind features (`api` and `http` by default, `full` for all) |
| `rachis-api` | `ApiError` (every 4xx and 5xx), `ApiResponse` and `ApiEnvelope` (every 2xx), `ApiRedirect` (every 3xx), cursor pages |
| `rachis-http` | `apply` middleware stack, `ClientIp`, `ClientType`, `user_agent`, `cookies`, `serve`, `init_tracing` |
| `rachis-crypto` | Argon2 `hash_secret` / `verify_secret`, `burn_verification_time`, opaque tokens, generated codes, `JwtKeys`, webhook signatures, authenticator codes, encryption |
| `rachis-pg` | Background jobs with retries and idempotency keys, on Postgres |
| `rachis-ratelimit` | `RateLimiter` trait, `MemoryRateLimiter`, `RedisRateLimiter`, `enforce` |
| `rachis-providers` | Email, SMS, payment and storage traits, `Log*` dev providers, Mailtrap, Termii, Paystack, R2, local disk |

## ✨ Features by concern

**Responses**
- One error shape for every 4xx and 5xx: `{ message, success: false, code?, data?, fields? }`.
- One success shape for every 2xx: `{ message, data, success: true }`. 204 and 205 have no body.
- 3xx redirects with `Location`, and 304 with no `Location`.
- 500s never leak: the detail goes to the logs, the client sees `Something went wrong.`
- 1xx is not covered because hyper sends `100 Continue` and `101 Switching Protocols` itself.

**Security**
- `ApiError::invalid_credentials()`: one 401 for an unknown account and a wrong password alike.
- `burn_verification_time`: an unknown account costs one Argon2 verification, so timing reveals nothing.
- `no-store`, `nosniff` and `X-Frame-Options: DENY` on every response.
- Cookies are always `HttpOnly`, and values that would inject attributes are refused.
- `X-Forwarded-For` is ignored unless `ProxyTrust` is on.

**Framework errors in the same shape**
- Unknown route, wrong method, timeout, oversized body and extractor rejections come back as JSON with codes `ROUTE_NOT_FOUND`, `METHOD_NOT_ALLOWED`, `REQUEST_TIMEOUT`, `PAYLOAD_TOO_LARGE`, `BAD_REQUEST`, `UNSUPPORTED_MEDIA_TYPE` or `INVALID_BODY`.

**Operations**
- Request ids on every response and in every tracing span.
- Rate limits shared across instances through Redis, failing open when Redis is down.
- `Log*` providers so every flow runs locally with no external service.

## 🗂️ Project structure

```
rachis/
  Cargo.toml                  workspace manifest: package fields, lints, dependency versions
  rustfmt.toml                120 columns, matching Klassivox
  crates/
    rachis/                   umbrella crate
      examples/quickstart.rs  a small service using every crate
    rachis-api/
      src/error.rs            ApiError, ErrorBody, conversions
      src/success.rs          ApiEnvelope, ApiResponse
      src/redirect.rs         ApiRedirect
      src/page.rs             PageQuery, Page
      src/codes.rs            the stable codes rachis itself sets
    rachis-http/
      src/axum.rs             apply, user_agent (the axum adapter)
      src/config.rs           HttpConfig, CorsConfig, RouteLimits
      src/client.rs           ClientIp, ProxyTrust, ClientType, truncate_user_agent
      src/cookies.rs          set_cookie, clear_cookie, read_cookie
      src/errors.rs           body rewrite for framework errors
      src/server.rs           serve, shutdown_signal, init_tracing
    rachis-crypto/            secret.rs, token.rs, random.rs, jwt.rs, webhook.rs, totp.rs, seal.rs
    rachis-pg/                jobs.rs, worker.rs, idempotency.rs, and sql/ to copy into migrations
    rachis-ratelimit/         one file: trait, memory and Redis backends, enforce
    rachis-providers/         email.rs, sms.rs, payment.rs, storage.rs, storage/local.rs
  .github/workflows/ci.yml    fmt, clippy and tests on every push and pull request
```

## ✅ Prerequisites

- Rust 1.88 or newer

## 🚀 Quick start

```sh
git clone git@github.com:Zunetra/rachis.git
cd rachis
cargo test --workspace --all-features
cargo run -p rachis --example quickstart --features full,jwt,local,server,webhook
```

In another terminal:

```sh
curl -i localhost:3000/login -H 'content-type: application/json' -d '{"email":"a@b.c","password":"x"}'
# HTTP/1.1 401 Unauthorized
# {"message":"Incorrect login details.","success":false,"code":"INVALID_CREDENTIALS"}

curl localhost:3000/nope
# {"message":"Not Found.","success":false,"code":"ROUTE_NOT_FOUND"}

curl -i -X POST localhost:3000/invites
# HTTP/1.1 201 Created
# location: /invites/1
# {"message":"Invite sent.","data":"<sha-256 of the token>","success":true}
```

## 🧭 Using rachis from another project

Add the umbrella crate from crates.io, with the features you use:

```toml
[dependencies]
rachis = { version = "0.2", features = ["full", "sqlx", "redis"] }
```

Handlers return `ApiError` for every failure and an `ApiResponse` or `ApiEnvelope` on success:

```rust
use rachis::api::{ApiError, ApiResponse};

async fn create_student() -> Result<ApiResponse<Student>, ApiError> {
    let student = insert_student().await?; // sqlx::Error becomes a 500 with the `sqlx` feature
    let location = format!("/students/{}", student.id);
    return Ok(ApiResponse::created("Student created.", student).location(location));
}
```

Wrap the router once:

```rust
let config = HttpConfig::new(1024 * 1024, Duration::from_secs(30))
    .cors(CorsConfig {
        allowed_origins: vec!["https://app.example.com".into()],
        extra_allowed_headers: vec!["x-step-up-token".into()], // plain strings; invalid names are skipped
    })
    // The full route pattern, including any prefix it is nested under.
    .route_limits(RouteLimits::new("/api/v1/scans", 25 * 1024 * 1024, Duration::from_secs(120)));

let app = rachis::http::apply(routes, &config);
rachis::http::serve(listener, app).await?; // `server` feature: finishes running requests on SIGTERM
```

`ClientIp` reads `ProxyTrust` from your state, so add `impl FromRef<AppState> for ProxyTrust`. See [`crates/rachis/examples/quickstart.rs`](crates/rachis/examples/quickstart.rs) for the whole wiring.

## ⚙️ Feature reference

| Feature (on `rachis`) | Effect |
| --- | --- |
| `api` (default) | `rachis::api` |
| `http` (default) | `rachis::http`; implies `api` |
| `crypto` | `rachis::crypto` |
| `ratelimit` | `rachis::ratelimit` |
| `providers` | `rachis::providers` |
| `axum` (default) | the axum adapter for `api` and `http`: `IntoResponse`, `apply`, extractors, `HeaderMap` cookie helpers |
| `pg` | `rachis::pg`: jobs and idempotency keys. Not in `full`, because it brings in a database driver |
| `full` | every module except `pg`, plus `axum` |
| `sqlx`, `argon2` | `From` conversions into `ApiError` |
| `jwt` | `JwtKeys`, plus a `From` conversion for `jsonwebtoken` errors. Turns on `crypto` |
| `webhook` | `sign_webhook`, `verify_webhook` and plain HMAC checks. Turns on `crypto` |
| `totp` | `TotpSecret` and recovery codes. Turns on `crypto` |
| `seal` | `SealKeys`, encryption for stored secrets. Turns on `crypto` |
| `server` | `serve`, `serve_until`, `shutdown_signal` and `init_tracing` |
| `openapi` | `utoipa::ToSchema` on `ErrorBody` and `ApiEnvelope` |
| `redis` | `RedisRateLimiter` |
| `mailtrap`, `termii`, `paystack`, `r2`, `local` | the matching concrete provider |

## 🏗️ Architecture

```mermaid
flowchart LR
    api[rachis-api]
    http[rachis-http] --> api
    crypto[rachis-crypto] -. feature api .-> api
    ratelimit[rachis-ratelimit] -. feature api .-> api
    providers[rachis-providers]
    umbrella[rachis] --> api & http & crypto & ratelimit & providers
```

`rachis-api` depends on no other rachis crate. Each other crate converts its own error into `ApiError`, because Rust's orphan rule would stop an app from writing that conversion once both types live outside it. For any other error, use `.map_err(ApiError::internal)`.

**Core and adapters.** `rachis-api` and `rachis-http` have no framework dependency in their core. `ApiError::render()`, `ApiResponse::render()` and `ApiRedirect::render()` reduce a response to a `u16` status, string headers and JSON body bytes; `ClientIp::resolve`, `ClientType::from_header`, `cookies::build_set_cookie` and `cookies::find_cookie` work on plain values. The `axum` feature is a thin adapter that only translates those results, so another framework means another adapter, not a rewrite. Build with `--no-default-features` and neither crate pulls in axum or tower-http.

Core and adapter APIs differ in three places:

| Core | With `axum` |
| --- | --- |
| `ApiError::status_code() -> u16`, `ApiError::from_status_code(u16, ..)` | also `status() -> StatusCode`, `from_status(StatusCode, ..)` |
| `.header(name, value)` on `ApiResponse` and `ApiRedirect` takes strings; an invalid name or value becomes a 500 when sent | same |
| `CorsConfig::extra_allowed_headers: Vec<String>` | same |

The middleware order, outermost first: request id, tracing span, CORS, error body rewrite, timeout, body limits, security headers.

## 🛠️ Planned

actix-web support is next, because Amanu and Ofin are moving to it. [docs/PLAN.md](docs/PLAN.md) lists what is waiting for a product to need it, and [docs/ADOPTION.md](docs/ADOPTION.md) how each product moves onto rachis.

## 🎯 What belongs here

Something is added when two products need it, or one needs it now, and it carries no product rules.

Roles, permissions, tenant scoping, session tables and business schemas stay in each product.

## 🚧 Current limits

- Stored files are held in memory while they are saved or read, so very large files are not a good fit yet.
- `LocalStorageProvider` does not keep a file's content type. The app stores it with its own record.
- `PaymentProvider` starts a checkout and verifies webhooks. It has no refunds, transfers or subaccounts.
- `Log*` providers are for development only. `LogEmailProvider` logs whole messages, including reset codes, and `LogPaymentProvider` accepts every webhook signature.

## 🧩 Conventions

- No crate depends on an application's `AppState`. Each takes its own small config struct.
- Heavy or optional dependencies sit behind feature flags, so a crate pulls only what a project uses.
- Explicit `return` is the house style; clippy's `needless_return` lint is allowed crate-wide.
- Section dividers in source use `// === Name`.

## 🩺 Troubleshooting

**`fatal: mismatched algorithms: client sha1; server sha256`**: the remote was created with SHA-256 object format. Recreate it with the default SHA-1. Cargo git dependencies need a SHA-1 repository.

## 🤝 Contributing

- Run `cargo fmt --all`, `cargo clippy --workspace --all-targets --all-features -- -D warnings` and `cargo test --workspace` before opening a pull request. CI runs the same three.
- Commits use conventional prefixes (`feat:`, `fix:`, `refactor:`, `chore:`, `docs:`, `test:`) on a single line.

The `rachis-pg` tests need a throwaway Postgres and are skipped without one:

```sh
docker run --rm -d --name rachis-test-db -e POSTGRES_PASSWORD=rachis -p 5499:5432 postgres:17-alpine
until docker exec rachis-test-db pg_isready -h 127.0.0.1 -U postgres; do sleep 1; done
TEST_DATABASE_URL=postgres://postgres:rachis@localhost:5499/postgres \
  cargo test --workspace --all-features -- --include-ignored
docker stop rachis-test-db
```

## 📄 License

[MIT](./LICENSE)
