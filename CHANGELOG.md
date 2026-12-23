# Changelog

All notable changes to the rachis crates. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/): while on 0.x, a breaking change
bumps the minor version.

Every crate in the workspace shares one version number.

## [Unreleased]

## [0.5.0] - 2026-12-23

Release notes: [docs/releases/release-notes-v0.5.0.md](docs/releases/release-notes-v0.5.0.md)

### Breaking

- `rachis-providers`: `EmailError`, `NotificationError` and `PaymentError` are
  now names for one enum, `ProviderError`, with `Rejected`, `Temporary`,
  `Credentials` and `Unknown`. `EmailError(text)` no longer compiles.
- `rachis-providers`: `StorageError` is `#[non_exhaustive]` and gains
  `PublicFilesOff`, so a `match` on it needs a `_` arm.
- `rachis-ratelimit`: `RateLimiter::hit` returns a `Hit` with the count and the
  time left, not only the count.

### Added

- `rachis-pg`: `Worker::schedule` with `Schedule::every`, `daily` and `weekly`,
  for jobs that repeat. Needs the new table in `SCHEDULES_SQL`.
- `rachis-pg`: `Worker::on_dead` and `DeadJobHandler`, called in the
  transaction that marks a job `dead`.
- `rachis-pg`: `JobError::retry_after`, for a provider that says how long to wait.
- `rachis-providers`: `put_public`, `delete_public` and `public_url` on
  `StorageProvider`, `R2Provider::with_public_bucket`,
  `LocalStorageProvider::with_public_folder` and `get_public`, and
  `PUBLIC_CACHE_CONTROL`.

### Fixed

- `rachis-providers`: Mailtrap, Termii and Paystack calls had no timeout. They
  now give up after 30 seconds, or after 5 when the provider cannot be reached.
- `rachis-ratelimit`: `Retry-After` was always the full window. It is now the
  time left in it.

## [0.4.0] - 2026-12-22

Release notes: [docs/releases/release-notes-v0.4.0.md](docs/releases/release-notes-v0.4.0.md)

### Breaking

- With the `sqlx` feature, a database error is no longer always a 500. Unique,
  foreign key and exclusion failures are a 409, check failures a 422, and
  transient errors a 503 with `Retry-After`.
- `ApiError` is `#[non_exhaustive]`, so a `match` on it needs a `_` arm.

### Changed

- `rachis-pg`: a transient database error in `EnqueueError` or
  `IdempotencyError` becomes a 503. Others stay a 500.
- CI tests against Postgres 17 and 18.
- The minimum supported Rust version is now 1.99, up from 1.88. CI checks it.

### Added

- `rachis-api`: `DbError`, which classifies a `sqlx::Error`, and `DbResultExt`
  with `on_unique`, `on_foreign_key` and `on_check`, behind `sqlx`.
- `rachis-api`: the `ALREADY_EXISTS`, `REFERENCE_CONFLICT`, `RECORD_CONFLICT`,
  `INVALID_VALUE` and `TRY_AGAIN` codes.
- `rachis-api`: `ApiError::ForbiddenWithData` and `ApiError::public_message`.
- A `tour` example: a terminal app with an opening scene, then a browser for
  the seven crates. It shows each crate's features, when to use it and its
  docs, with a paged help page. `--list` prints the crates without a
  terminal. The tour uses `ratatui` as a dev dependency only, so no published
  crate depends on it.

## [0.3.0] - 2026-12-22

Release notes: [docs/releases/release-notes-v0.3.0.md](docs/releases/release-notes-v0.3.0.md)

### Breaking

- **No crate turns anything on by default.** List `axum` or `actix`, and every
  module you use. In 0.2, `api`, `http` and `axum` were on.
- `full` no longer includes `axum`. It turns on modules, not a framework.
- `rachis-crypto` and `rachis-ratelimit` need their `api` feature for the
  conversions into `ApiError`. The `rachis` crate turns it on for you.
- The `server` feature no longer turns on `axum`. `serve` and `serve_until`
  need both.

### Added

- actix-web 4 support behind `actix` in every crate that touches HTTP. Both
  frameworks can be on together.
- `rachis-api`: `ResponseError` for `ApiError`; `Responder` for `ApiEnvelope`,
  `ApiResponse` and `ApiRedirect`; `actix::into_actix`.
- `rachis-http`: the `actix` module with `protect`, `extractors`, `user_agent`
  and the cookie helpers, and `FromRequest` for `ClientIp` and `ClientType`.
- `rachis-pg`: `FromRequest` for `IdempotencyKey`.
- `ApiError` is `Clone`.
- The `quickstart_actix` example.

### Documentation

- Every crate has a full guide, shown on crates.io and docs.rs.
- The examples in every README are compiled as doctests.

## [0.2.0] - 2026-12-22

Release notes: [docs/releases/release-notes-v0.2.0.md](docs/releases/release-notes-v0.2.0.md)

### Breaking

- `StorageProvider` requires `get` and `delete`.
- `StorageError` is an enum: `NotFound`, `InvalidKey` and `Provider`.
- Every storage provider refuses unsafe keys: empty, absolute, containing `.`
  or `..` segments, backslashes, colons or control characters.
- `EmailProvider::send` and `NotificationProvider::send_sms` return a
  `SendReceipt` with the provider's message id.
- `HttpConfig` is built with `HttpConfig::new` instead of a struct literal.
- `rachis`: the `jwt` feature also turns on `crypto`.

### Added

- `rachis-providers`: `LocalStorageProvider` behind `local`, with signed,
  expiring links.
- `rachis-http`: `RouteLimits`, for a route that needs its own body limit and
  timeout. `serve`, `serve_until`, `shutdown_signal` and `init_tracing` behind
  `server`.
- `rachis-crypto`: `JwtKeys` behind `jwt`; `sign_webhook`, `verify_webhook`,
  `hmac_sha256_hex`, `verify_hmac_sha256` and `verify_hmac_sha512` behind
  `webhook`.
- `rachis-api`: the `INVALID_TOKEN` code.
- `rachis-pg`, a new crate: `enqueue` and `Worker` for background jobs with
  retries, and `begin_idempotent` and `finish_idempotent` for idempotency keys.
  The umbrella crate re-exports it behind `pg`.
- `rachis-api`: `PageQuery`, `PageRequest` and `Page` for cursor pages, and the
  codes `INVALID_PAGE_LIMIT`, `INVALID_CURSOR`, `IDEMPOTENCY_KEY_REQUIRED` and
  `IDEMPOTENCY_CONFLICT`.
- `rachis-crypto`: `TotpSecret`, `generate_recovery_codes` and
  `normalize_recovery_code` behind `totp`, and `SealKeys` behind `seal`.

### Changed

- `ContentDisposition::header_value` strips backslashes and control characters,
  and sends names with accents or other non-ASCII letters in encoded form.

### Documentation

- `docs/PLAN.md` holds the designs and build order for later versions, and
  `docs/ADOPTION.md` the steps for moving each Zunetra backend.

## [0.1.0] - 2026-12-05

Release notes: [docs/releases/release-notes-v0.1.0.md](docs/releases/release-notes-v0.1.0.md)

The first release of rachis: one set of conventions for Rust web backends,
so every service answers with the same error shape, the same success
envelope and the same security defaults instead of each project drifting on
its own.

### Highlights

- **One error shape for every 4xx and 5xx.** `ApiError` has a variant per
  status and always renders `{ message, success: false, code?, data?, fields? }`.
  A 500 logs its cause and only ever tells the client `Something went wrong.`
- **One success shape for every 2xx.** `ApiResponse` renders
  `{ message, data, success: true }` with the right status, `Location` on a
  201, and no body on 204 and 205. `ApiRedirect` covers every 3xx.
- **Login failures that reveal nothing.** `ApiError::invalid_credentials()` is
  the same 401 for an unknown account and a wrong password, and
  `burn_verification_time` makes both take the same time.
- **Framework errors in the same shape.** Unknown routes, wrong methods,
  timeouts, oversized bodies and extractor rejections come back as JSON with
  stable codes instead of plain text.
- **No framework lock-in.** The core of `rachis-api` and `rachis-http` has no
  web framework dependency. axum support is the default `axum` feature;
  actix-web is planned as a second adapter on the same core.

### Added

- `rachis-api`: `ApiError` with one variant per 4xx and 5xx status;
  `ApiResponse` and `ApiEnvelope` for every 2xx; `ApiRedirect` for every 3xx;
  `ApiError::invalid_credentials()` and `ApiError::validation()` with
  per-field messages. Features `sqlx`, `argon2` and `jwt` add `From`
  conversions, and `openapi` derives `utoipa::ToSchema`.
- `rachis-http`: the `apply` middleware stack (request id, tracing span, CORS,
  timeout, body limits, `no-store`, `nosniff`, `X-Frame-Options: DENY`),
  `ClientIp` with `ProxyTrust`, `ClientType`, `user_agent`, and `HttpOnly`
  cookie helpers that refuse attribute injection.
- `rachis-crypto`: Argon2 `hash_secret` and `verify_secret` on the blocking
  pool, `burn_verification_time`, `opaque_token` with `hash_token` and
  `token_prefix`, `secure_eq`, `numeric_code`, `random_hex`,
  `random_from_alphabet` and `generate_temp_password`.
- `rachis-ratelimit`: the `RateLimiter` trait, `MemoryRateLimiter`,
  `RedisRateLimiter` behind `redis`, and `enforce`, which fails open when the
  backend is down.
- `rachis-providers`: email, SMS, payment and storage traits with `Log*`
  development providers, and Mailtrap, Termii, Paystack and Cloudflare R2
  behind features.
- `rachis`: an umbrella crate re-exporting the others behind features, with
  `full` for everything.

### Install

```toml
[dependencies]
rachis = { version = "0.1", features = ["full"] }
```

Minimum supported Rust version: 1.88.

[Unreleased]: https://github.com/Zunetra/rachis/compare/v0.5.0...HEAD
[0.5.0]: https://github.com/Zunetra/rachis/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/Zunetra/rachis/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/Zunetra/rachis/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/Zunetra/rachis/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/Zunetra/rachis/releases/tag/v0.1.0
