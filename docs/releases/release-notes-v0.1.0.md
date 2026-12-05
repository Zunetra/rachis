<h3 align="center">v0.1.0: one set of conventions for Rust web backends</h3>

<p align="center">
  One error shape · One success envelope · Safe logins · JSON framework errors · No framework lock-in
</p>

## Install

```toml
[dependencies]
rachis = { version = "0.1", features = ["full"] }
```

Or pick only the crates you need: `rachis-api`, `rachis-http`, `rachis-crypto`, `rachis-ratelimit`, `rachis-providers`. Minimum supported Rust version: 1.88.

## Why rachis

Every backend ends up writing the same error type, the same response wrapper, the same middleware and the same token helpers, and each copy drifts. rachis keeps them in one place, so every service answers the same way and a client written for one can read them all.

## What you get

### One error shape for every 4xx and 5xx

`ApiError` has a variant for every client and server error status, and every one renders as:

```json
{ "message": "School not found", "success": false, "code": "SCHOOL_NOT_FOUND" }
```

Clients branch on `code`, never on `message`. `data` and per-field `fields` appear only on the errors that carry them, such as `ApiError::validation(...)`. A 500 logs its real cause and only ever tells the client `Something went wrong.`

### One success shape for every 2xx, and every 3xx

`ApiResponse` renders `{ message, data, success: true }` with the right status: `created` with a `Location` header, `accepted`, `no_content` with no body, and the rest. `ApiRedirect` covers every redirect, from `see_other` after a form post to `not_modified` with an `ETag`.

### Logins that reveal nothing

`ApiError::invalid_credentials()` is the same 401 `INVALID_CREDENTIALS` whether the account does not exist or the password is wrong. `burn_verification_time` makes both cases take one Argon2 verification, so response timing cannot tell them apart either.

### Framework errors in the same shape

Wrap your router once with `rachis::http::apply` and unknown routes, wrong methods, timeouts, oversized bodies and malformed JSON all come back as JSON with stable codes (`ROUTE_NOT_FOUND`, `METHOD_NOT_ALLOWED`, `REQUEST_TIMEOUT`, `PAYLOAD_TOO_LARGE`, `BAD_REQUEST`) instead of plain text. The same call adds request ids, a tracing span, CORS, body limits and `no-store`, `nosniff` and `X-Frame-Options: DENY` on every response.

### Batteries for the rest of the backend

- **`rachis-crypto`**: Argon2 hashing on the blocking pool, opaque bearer tokens stored only as SHA-256, constant-time comparison, and codes people type (OTPs, referral codes, temporary passwords).
- **`rachis-ratelimit`**: a rate limiter trait with in-memory and Redis backends; `enforce` checks several limits at once and fails open if Redis is down.
- **`rachis-providers`**: email, SMS, payment and storage traits, logging providers so every flow runs locally with no external service, and Mailtrap, Termii, Paystack and Cloudflare R2 behind features.

### No framework lock-in

The core of `rachis-api` and `rachis-http` has no web framework dependency. axum support is the default `axum` feature. actix-web is planned as a second adapter on the same core, with the same wire shapes and the same tests.

## Crates in this release

| Crate | Version |
| --- | --- |
| `rachis` | 0.1.0 |
| `rachis-api` | 0.1.0 |
| `rachis-http` | 0.1.0 |
| `rachis-crypto` | 0.1.0 |
| `rachis-ratelimit` | 0.1.0 |
| `rachis-providers` | 0.1.0 |

Full list of additions: [CHANGELOG.md](https://github.com/Zunetra/rachis/blob/main/CHANGELOG.md). A runnable service using every crate: [examples/quickstart.rs](https://github.com/Zunetra/rachis/blob/main/crates/rachis/examples/quickstart.rs).
