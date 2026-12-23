<h1 align="center">rachis</h1>

<h3 align="center">The shared backbone for Rust web backends.</h3>

<p align="center">
  Responses · Middleware · Tokens and crypto · Rate limits · Jobs · Providers<br/>
  <b>A Cargo workspace of small crates that keep every backend's conventions in one place.</b>
</p>

<p align="center">
  <a href="https://crates.io/crates/rachis"><img alt="crates.io" src="https://img.shields.io/crates/v/rachis.svg"/></a>
  <a href="https://docs.rs/rachis"><img alt="docs.rs" src="https://img.shields.io/docsrs/rachis"/></a>
  <a href="https://github.com/Zunetra/rachis/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/Zunetra/rachis/actions/workflows/ci.yml/badge.svg"/></a>
  <a href="./LICENSE"><img alt="MIT License" src="https://img.shields.io/badge/license-MIT-blue.svg"/></a>
  <img alt="MSRV 1.99" src="https://img.shields.io/badge/rustc-1.99%2B-orange.svg"/>
  <img alt="Edition 2024" src="https://img.shields.io/badge/edition-2024-dea584.svg"/>
</p>

---

## 📖 Contents

- [What rachis is](#-what-rachis-is)
- [Framework support](#-framework-support)
- [Crates](#-crates)
- [Features by concern](#-features-by-concern)
- [Project structure](#%EF%B8%8F-project-structure)
- [Prerequisites](#-prerequisites)
- [Quick start](#-quick-start)
- [Using rachis in your app](#-using-rachis-in-your-app)
- [Worked examples](#-worked-examples)
- [Reference](#%EF%B8%8F-reference)
- [Architecture](#%EF%B8%8F-architecture)
- [What belongs here](#-what-belongs-here)
- [Current limits](#-current-limits)
- [Planned](#%EF%B8%8F-planned)
- [Troubleshooting](#-troubleshooting)
- [Contributing](#-contributing)

## 🌾 What rachis is

A rachis is the spine of a grain head, the part every grain hangs from. This repository does that job for Rust web backends. The things every service needs live here once, instead of being copied into each project and drifting apart.

It started inside Zunetra, where that drift was real: two backends answered errors in different shapes, so a client written for one could not read the other.

rachis is not a framework. You keep axum or actix-web, your own state, your own database schema and your own rules about who may do what.

**Status: 0.5.0.** The API can still change between minor versions while rachis is on 0.x. [CHANGELOG.md](CHANGELOG.md) lists every change, with breaking ones first.

## 🔌 Framework support

| Framework | Feature | Wrap your app with |
| --- | --- | --- |
| actix-web 4 | `actix` | `rachis::http::actix::protect` |
| axum 0.8 | `axum` | `rachis::http::apply` |
| Neither | `api` and `http` | Your own adapter over the framework-free core |

You choose with a feature, and neither is on by default. Both live in the same crates, so every app depends on the same `rachis`.

Both adapters send the same JSON and error codes, and the same behaviour tests run against each. One difference: the actix adapter also puts the security headers on timeouts and CORS preflight answers.

## 📦 Crates

Use the `rachis` crate and pick features, or depend on a single crate directly. All of them share one version number, and each name links to its guide.

| Crate | What it gives you |
| --- | --- |
| [`rachis`](crates/rachis/README.md) | Re-exports the others behind features |
| [`rachis-api`](crates/rachis-api/README.md) | Errors, success responses, redirects and cursor pages |
| [`rachis-http`](crates/rachis-http/README.md) | Middleware, limits per route, caller details, cookies, startup and shutdown |
| [`rachis-crypto`](crates/rachis-crypto/README.md) | Password hashing, tokens, JWTs, webhook signatures, authenticator codes, encryption |
| [`rachis-ratelimit`](crates/rachis-ratelimit/README.md) | Rate limits in memory or Redis |
| [`rachis-providers`](crates/rachis-providers/README.md) | Email, SMS, payments and file storage |
| [`rachis-pg`](crates/rachis-pg/README.md) | Background jobs, schedules and idempotency keys on Postgres |

## ✨ Features by concern

**Responses**
- One error shape for every 4xx and 5xx, and one success shape for every 2xx.
- A 500 never leaks its cause. The detail goes to the logs and the client sees `Something went wrong.`
- The framework's own errors, such as an unknown route or an oversized body, come back in the same shape.
- Cursor pages for lists, with no count query.

**HTTP**
- A request id on every response and in every log span.
- A body limit and a timeout, with separate limits for routes such as uploads.
- CORS for the exact origins you list.
- `no-store`, `nosniff` and `X-Frame-Options: DENY`, unless a response sets its own.
- `HttpOnly` cookies that refuse values which would inject attributes.
- `X-Forwarded-For` ignored unless you say your proxy can be trusted.

**Accounts and secrets**
- Argon2 password hashing that does not block the async runtime.
- Failed logins that look the same, and take the same time, whether or not the account exists.
- JWTs with your own claims, a required type, and secret rotation.
- Authenticator app codes that work once, and recovery codes.
- Encryption for secrets you must read back, with key rotation.

**Background work and retries**
- Jobs saved in the same transaction as the change that needs them, then retried with growing waits.
- Jobs that repeat daily, weekly or at an interval, once however many servers there are.
- A hook that tells your app when a job is given up.
- Idempotency keys, so a request sent twice applies once.
- Signed webhooks, sent and received, with old ones refused.

**Outside services**
- Email through Mailtrap, SMS through Termii, checkouts through Paystack.
- Files in Cloudflare R2 or on local disk, with links that expire, or lasting ones for public files.
- Errors that say whether to try again, and calls that never hang.
- A `Log*` version of each, so every flow runs on your machine with no accounts.

## 🗂️ Project structure

```text
rachis/
  Cargo.toml                    workspace: version, lints, shared dependency versions
  CHANGELOG.md                  every change, by version
  crates/
    rachis/
      examples/
        quickstart.rs           a small axum service using most crates
        quickstart_actix.rs     the same kind of service on actix-web
        tour/                   a terminal tour of the crates, with an opening
    rachis-api/src/
      db.rs                     DbError and DbResultExt, behind `sqlx`
      error.rs                  ApiError, ErrorBody
      success.rs, redirect.rs   ApiEnvelope, ApiResponse, ApiRedirect
      page.rs                   PageQuery, PageRequest, Page
      codes.rs                  the error codes rachis sets
      axum.rs, actix.rs         framework adapters
    rachis-http/src/
      config.rs                 HttpConfig, CorsConfig, RouteLimits
      client.rs, cookies.rs     ClientIp, ClientType, cookie rules
      errors.rs                 how framework errors are rewritten
      axum.rs, serve.rs         apply, extractors, serve
      actix/                    protect, extractors, cookie helpers
      server.rs                 shutdown_signal, init_tracing
    rachis-crypto/src/          one file per concern: secret, token, random, jwt, webhook, totp, seal
    rachis-ratelimit/src/       RateLimiter, both backends, enforce
    rachis-providers/src/       email, sms, payment, storage
    rachis-pg/
      sql/                      tables to copy into your own migrations
      src/                      jobs, schedule, worker, idempotency
  docs/
    PLAN.md                     designs, and what is waiting for a product to need it
    ADOPTION.md                 how each Zunetra backend moves onto rachis
    releases/                   release notes
```

## ✅ Prerequisites

- Rust 1.99 or newer
- Postgres, only for `rachis-pg`
- Redis, only for `RedisRateLimiter`

## 🚀 Quick start

Both examples run on their own, with no database and no accounts. They use port 3000, so run one at a time.

```sh
git clone https://github.com/Zunetra/rachis.git
cd rachis

# actix-web
cargo run -p rachis --example quickstart_actix --features actix,crypto,ratelimit,server

# or axum
cargo run -p rachis --example quickstart --features axum,full,jwt,local,server,webhook
```

Want to see the crates first? The tour is a terminal app: a short opening, then a browser with each crate's features, when to use it, and its docs. `?` shows the keys.

```sh
cargo run -p rachis --example tour
```

In another terminal, against either one:

```sh
curl -i localhost:3000/login -H 'content-type: application/json' -d '{"email":"a@b.c","password":"x"}'
# HTTP/1.1 401 Unauthorized
# {"message":"Incorrect login details.","success":false,"code":"INVALID_CREDENTIALS"}

curl localhost:3000/nope
# {"message":"Not Found.","success":false,"code":"ROUTE_NOT_FOUND"}
```

The axum example also saves files:

```sh
curl -X POST localhost:3000/files --data 'hello'
# {"message":"File saved.","data":"http://localhost:3000/files/uploads/...","success":true}
```

## 🧭 Using rachis in your app

**Nothing is on by default.** Pick a framework, then add what you use. These are two complete services that do the same thing.

### actix-web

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

Four things to know about actix-web:

- **Wrap with `protect` last,** so it runs outermost.
- **Register each path once with `web::resource`.** The `.route(..)` shortcut answers a wrong method with 404 instead of 405.
- **Check logins in middleware.** actix reads a handler's arguments together, so a bad body can answer 400 before a login check answers 401.
- **Use `test::try_call_service` in tests.** A timeout arrives as an `Err` whose `error_response` is the finished answer.

### axum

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

`ClientIp` reads `ProxyTrust` from your state, so add `impl FromRef<AppState> for ProxyTrust` when you use it.

## 🧪 Worked examples

These work with both frameworks. The link after each one goes to its full guide.

### Sign and check a JWT

Feature `jwt`. rachis sets and checks `iat`, `exp`, `iss`, `aud` and `typ`, so your claims cannot use those names. [Guide](crates/rachis-crypto/README.md#jwts)

```rust
use std::time::Duration;

use rachis::api::ApiError;
use rachis::crypto::{JwtError, JwtKeys};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct SessionClaims {
    sub: String,
}

fn start_session(keys: &JwtKeys, user_id: &str) -> Result<String, JwtError> {
    let claims = SessionClaims { sub: user_id.to_string() };
    return keys.sign("access", &claims, Duration::from_secs(900));
}

fn signed_in_user(keys: &JwtKeys, token: &str) -> Result<String, ApiError> {
    let session = keys.verify::<SessionClaims>("access", token)?; // a bad token becomes a 401
    return Ok(session.claims.sub);
}
```

### Limit login attempts

Feature `ratelimit`. [Guide](crates/rachis-ratelimit/README.md)

```rust
use std::time::Duration;

use rachis::api::ApiError;
use rachis::ratelimit::{Limit, RateLimiter, enforce};

async fn check_login_attempts(limiter: &dyn RateLimiter, ip: &str) -> Result<(), ApiError> {
    let limit = Limit::new(format!("login:ip:{}", ip), 10, Duration::from_secs(900));
    enforce(limiter, &[limit]).await?; // over the limit becomes a 429 with Retry-After
    return Ok(());
}
```

### Run a job after a change is saved

Features `pg` and `sqlx`. Copy [`jobs.sql`](crates/rachis-pg/sql/jobs.sql) into a migration first. [Guide](crates/rachis-pg/README.md#jobs)

```rust
use rachis::api::ApiError;
use rachis::http::shutdown_signal;
use rachis::pg::{Job, JobError, JobHandler, JobOptions, Worker, WorkerConfig, enqueue};
use sqlx::PgPool;

async fn save_scan(pool: &PgPool, scan_id: i64) -> Result<(), ApiError> {
    let mut tx = pool.begin().await?;
    sqlx::query("INSERT INTO scans (id) VALUES ($1)").bind(scan_id).execute(&mut *tx).await?;
    enqueue(&mut tx, "read_scan", &scan_id, JobOptions::default()).await?;
    tx.commit().await?;
    return Ok(());
}

struct ReadScan;

#[async_trait::async_trait]
impl JobHandler for ReadScan {
    async fn run(&self, job: &Job) -> Result<(), JobError> {
        let scan_id = job.parse::<i64>()?;
        println!("reading scan {}", scan_id);
        return Ok(());
    }
}

// Start this once, next to your server.
async fn run_worker(pool: PgPool) {
    Worker::new(pool, WorkerConfig::default()).handle("read_scan", ReadScan).run(shutdown_signal()).await;
}
```

**A job can run more than once,** for example when a worker stops just before recording that it finished. Every handler must be safe to repeat.

Jobs can also [repeat on a schedule](crates/rachis-pg/README.md#repeating-jobs), and [tell your app when they are given up](crates/rachis-pg/README.md#when-a-job-is-given-up).

### Send an email from a job

Features `pg` and `providers`. The error says whether to try again. [Guide](crates/rachis-providers/README.md#when-a-call-fails)

```rust
use rachis::pg::JobError;
use rachis::providers::{EmailProvider, ProviderError};

async fn send_receipt(email: &dyn EmailProvider, to: &str) -> Result<(), JobError> {
    return match email.send(to, "Your receipt", "Thank you for your order.").await {
        Ok(_) => Ok(()),
        Err(ProviderError::Temporary { detail, retry_after }) => {
            Err(JobError::retry_after(detail, retry_after.unwrap_or_default()))
        }
        // It may have been sent. A second email is fine, but never repeat a payment this way.
        Err(ProviderError::Unknown(detail)) => Err(JobError::retry(detail)),
        Err(err) => Err(JobError::fatal(err.to_string())),
    };
}
```

### Apply a repeated request once

Features `pg` and `sqlx`, and [`idempotency.sql`](crates/rachis-pg/sql/idempotency.sql). `IdempotencyKey` is a handler argument in both frameworks. [Guide](crates/rachis-pg/README.md#idempotency-keys)

```rust
use rachis::api::ApiError;
use rachis::pg::{Idempotency, IdempotencyKey, begin_idempotent, finish_idempotent};
use serde_json::{Value, json};
use sqlx::PgPool;

async fn create_order(pool: &PgPool, key: &IdempotencyKey, body: &[u8]) -> Result<(u16, Value), ApiError> {
    let scope = "client-1:create_order";
    let mut tx = pool.begin().await?;
    if let Idempotency::Replay { status, response } = begin_idempotent(&mut tx, scope, key, body).await? {
        return Ok((status, response)); // already done: send the same answer
    }

    let order = json!({ "id": 1 }); // make your change here, using `tx`
    finish_idempotent(&mut tx, scope, key, 201, &order).await?;
    tx.commit().await?;
    return Ok((201, order));
}
```

### Answer a database error

Feature `sqlx`. `?` already gives a duplicate a 409 and a deadlock a 503. Name the failure you expect to say more. [Guide](crates/rachis-api/README.md#database-errors)

```rust
use rachis::api::{ApiError, DbResultExt};
use sqlx::PgPool;

async fn add_supplier(pool: &PgPool, code: &str) -> Result<(), ApiError> {
    sqlx::query("INSERT INTO suppliers (code) VALUES ($1)")
        .bind(code)
        .execute(pool)
        .await
        .on_unique("That supplier code is taken.", "SUPPLIER_CODE_TAKEN")?;
    return Ok(());
}
```

### Return a page of results

Feature `sqlx`. [Guide](crates/rachis-api/README.md#pages)

```rust
use rachis::api::{ApiError, Page, PageQuery};
use sqlx::PgPool;

async fn list_students(pool: &PgPool, query: &PageQuery) -> Result<Page<String>, ApiError> {
    let request = query.resolve::<i64>(20, 100)?; // default limit, largest limit
    let rows: Vec<(i64, String)> =
        sqlx::query_as("SELECT id, name FROM students WHERE $1::bigint IS NULL OR id > $1 ORDER BY id LIMIT $2")
            .bind(request.after)
            .bind(request.fetch_limit())
            .fetch_all(pool)
            .await?;

    let page = Page::from_rows(rows, request.limit, |(id, _)| *id)?;
    return Ok(page.map(|(_, name)| name));
}
```

### Send and receive webhooks

Feature `webhook`. Check the raw body, before parsing it. [Guide](crates/rachis-crypto/README.md#webhooks)

```rust
use std::time::Duration;

use rachis::crypto::{WebhookError, sign_webhook, verify_webhook};

fn signature_header(secret: &str, now: u64, body: &[u8]) -> String {
    return sign_webhook(secret, now, body); // t=<unix seconds>,v1=<hex>
}

fn check_webhook(secret: &str, header: &str, body: &[u8], now: u64) -> Result<(), WebhookError> {
    return verify_webhook(&[secret], header, body, now, Duration::from_secs(300));
}
```

### Store a file

Feature `local`, or `r2` for Cloudflare. [Guide](crates/rachis-providers/README.md#files)

```rust
use rachis::providers::{ContentDisposition, StorageError, StorageProvider};

async fn save_scan(files: &dyn StorageProvider, scan: Vec<u8>) -> Result<String, StorageError> {
    let key = "cases/42/scan.jpg";
    files.put(key, scan, "image/jpeg").await?;
    return files.presigned_url(key, ContentDisposition::Inline, "scan.jpg").await; // lasts five minutes
}
```

Local links point at a route in your own app, which must call `verify_link` before serving the file.

Files anyone may see, such as product photos, can have [an address that lasts](crates/rachis-providers/README.md#public-files).

### Check an authenticator code

Feature `totp`. [Guide](crates/rachis-crypto/README.md#authenticator-codes)

```rust
use rachis::api::ApiError;
use rachis::crypto::TotpSecret;

fn check_code(secret: &TotpSecret, code: &str, now: u64, last_used_step: Option<u64>) -> Result<u64, ApiError> {
    // Save the returned step and pass it next time, so a code never works twice.
    return secret.verify(code, now, last_used_step).ok_or_else(|| ApiError::bad_request("That code is not right."));
}
```

Store the secret encrypted, which `SealKeys` in the `seal` feature does.

## ⚙️ Reference

### Features

Nothing is on by default.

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

### Response shapes

| Answer | Body |
| --- | --- |
| 2xx | `{ "message", "data", "success": true }` |
| 204, 205 and 3xx | No body |
| 4xx and 5xx | `{ "message", "success": false, "code"?, "data"?, "fields"? }` |

Clients should branch on `code`, never on `message`.

### Error codes rachis sets

Your app adds its own next to these.

| Code | Status | When |
| --- | --- | --- |
| `INVALID_CREDENTIALS` | 401 | Any failed login |
| `INVALID_TOKEN` | 401 | A JWT is expired, altered or of another type |
| `RATE_LIMITED` | 429 | Over a rate limit |
| `VALIDATION_FAILED` | 422 | One or more fields are wrong; see `fields` |
| `INVALID_PAGE_LIMIT`, `INVALID_CURSOR` | 400 | A bad page query |
| `INVALID_CLIENT_TYPE` | 400 | `X-Client-Type` is not `web` or `app` |
| `ALREADY_EXISTS` | 409 | A record with the same unique value exists |
| `REFERENCE_CONFLICT` | 409 | A related record is missing, or this one is still in use |
| `RECORD_CONFLICT` | 409 | The record conflicts with another, such as an overlapping booking |
| `INVALID_VALUE` | 422 | The database refused a value |
| `TRY_AGAIN` | 503 | The database was busy. Nothing was changed |
| `IDEMPOTENCY_KEY_REQUIRED` | 400 | The key is missing or unusable |
| `IDEMPOTENCY_CONFLICT` | 409 | The key was used for a different request |
| `ROUTE_NOT_FOUND` | 404 | No such route |
| `METHOD_NOT_ALLOWED` | 405 | The route exists, but not for this method |
| `REQUEST_TIMEOUT` | 408 | The request took too long |
| `PAYLOAD_TOO_LARGE` | 413 | The body is over its limit |
| `UNSUPPORTED_MEDIA_TYPE` | 415 | The wrong content type |
| `INVALID_BODY` | 422 | The body does not fit the expected type |
| `BAD_REQUEST` | 400 | Any other request the framework refused |

### Worker defaults

| Setting | Default |
| --- | --- |
| Jobs at once | 4 |
| Looks for new jobs | Every 2 seconds |
| Another worker takes over a dead one's job | After 1 minute |
| Attempts | 5 |
| Wait before a retry | From 10 seconds, doubling up to 1 hour |

### Environment variables

rachis never reads your settings. Your app reads them and passes them in. There are two exceptions:

```sh
# Read by init_tracing. Overrides the filter passed in code.
RUST_LOG=my_app=info,sqlx=warn

# Read only by the rachis-pg tests. Use a throwaway database.
TEST_DATABASE_URL=postgres://postgres:rachis@localhost:5499/postgres
```

## 🏗️ Architecture

```mermaid
flowchart LR
    app[Your app] --> umbrella[rachis]
    umbrella --> api & http & crypto & ratelimit & providers & pg
    http[rachis-http] --> api[rachis-api]
    pg[rachis-pg] --> api
    crypto[rachis-crypto] -.-> api
    ratelimit[rachis-ratelimit] -.-> api
    providers[rachis-providers] -.-> crypto
```

Dotted lines are optional.

**Core and adapters.** The rules in `rachis-api` and `rachis-http` do not depend on a framework. For example, `ApiError::render()` returns a status, a body and a `Retry-After` value. The `axum` and `actix` features only translate those results, so another framework needs another adapter, not a rewrite.

**Errors.** Each crate converts its own errors into `ApiError`, because Rust does not let an app write that conversion between two types it does not own.

**Middleware order,** outermost first: request id, log span, CORS, framework error rewrite, timeout and body limit, security headers.

**Your database stays yours.** `rachis-pg` runs no migrations. You copy its SQL and add whatever schema or row level security you use.

## 🎯 What belongs here

Something is added when both are true:

1. Two products need it, or one needs it now.
2. It carries no product rules.

Roles, permissions, tenant rules, session tables and business schemas stay in each product.

## 🚧 Current limits

- Files are held in memory while they are saved or read, so very large files are not a good fit.
- `LocalStorageProvider` does not keep a file's content type. Store it with your own record.
- `PaymentProvider` starts checkouts and verifies webhooks. It has no refunds, transfers or subaccounts.
- `rachis-pg` needs Postgres. SQLite is not supported.
- `Log*` providers are for development only. `LogEmailProvider` logs whole messages, including reset codes, and `LogPaymentProvider` accepts every webhook signature.

## 🛠️ Planned

0.6 completes payments and adds WhatsApp and delivery reports. [docs/PLAN.md](docs/PLAN.md) has the designs and the ideas waiting for a product to need them, and [docs/ADOPTION.md](docs/ADOPTION.md) covers moving each Zunetra backend onto rachis.

## 🩺 Troubleshooting

| Problem | Cause and fix |
| --- | --- |
| A large upload gets a 413 | Add `RouteLimits` for that route, using its full pattern with every prefix, such as `/api/v1/scans/{id}`. A pattern that matches nothing is ignored |
| An upload gets a 408 on a slow connection | The timeout includes receiving the body. Raise it in the same `RouteLimits` |
| Everyone shares one rate limit | The app is behind a proxy, so every caller has its address. Set `ProxyTrust(true)`, but only if the proxy overwrites `X-Forwarded-For` |
| A wrong method gives 404 on actix | Use `web::resource` once per path, not `.route(..)` |
| `rachis::api` or `rachis::http` is not found | Nothing is on by default. Add `actix` or `axum` |
| `rachis-pg` cannot find its tables | Copy the SQL into a migration, and check the connection's `search_path` |
| The `rachis-pg` tests say "ignored" | They need a database. See [Contributing](#-contributing) |

## 🤝 Contributing

Run these before opening a pull request:

```sh
cargo fmt --all
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
```

The `rachis-pg` tests also need a throwaway Postgres:

```sh
docker run --rm -d --name rachis-test-db -e POSTGRES_PASSWORD=rachis -p 5499:5432 postgres:17-alpine
until docker exec rachis-test-db pg_isready -h 127.0.0.1 -U postgres; do sleep 1; done
TEST_DATABASE_URL=postgres://postgres:rachis@localhost:5499/postgres \
  cargo test --workspace --all-features -- --include-ignored
docker stop rachis-test-db
```

The Rust examples in every README are compiled by `cargo test`, so update them when an API changes.

CI runs all of this, checks each feature on its own, builds the docs, and checks Rust 1.99.

- **Commits:** one line with a conventional prefix, such as `feat:`, `fix:`, `refactor:`, `chore:`, `docs:` or `test:`.
- **Style:** explicit `return`, and `// === Name` for sections in source files.
- **Dependencies:** heavy or optional ones go behind a feature.
- **State:** no crate may depend on an app's `AppState`. Each takes its own small config.

## 📄 License

[MIT](./LICENSE)
