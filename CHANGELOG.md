# Changelog

All notable changes to the rachis crates. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/): while on 0.x, a breaking change
bumps the minor version.

Every crate in the workspace shares one version number.

## [Unreleased]

## [0.1.0] - Unreleased

### Added

- `rachis-api`: `ApiError` with one variant per 4xx and 5xx status, rendered as
  `{ message, success: false, code?, data?, fields? }`; `ApiResponse` and
  `ApiEnvelope` for every 2xx; `ApiRedirect` for every 3xx;
  `ApiError::invalid_credentials()` and `ApiError::validation()`. Features
  `sqlx`, `argon2` and `jwt` add `From` conversions, and `openapi` derives
  `utoipa::ToSchema`.
- `rachis-http`: `apply` middleware stack (request id, tracing, CORS, timeout,
  body limits, security headers, JSON bodies for framework errors),
  `ClientIp` with `ProxyTrust`, `ClientType`, `user_agent` and cookie helpers.
- `rachis-crypto`: Argon2 `hash_secret` and `verify_secret`,
  `burn_verification_time`, opaque tokens with `hash_token`, `secure_eq`,
  and generated codes.
- `rachis-ratelimit`: the `RateLimiter` trait, `MemoryRateLimiter`,
  `RedisRateLimiter` behind `redis`, and `enforce`, which fails open.
- `rachis-providers`: email, SMS, payment and storage traits with `Log*`
  development providers, and Mailtrap, Termii, Paystack and R2 behind features.
- `rachis`: umbrella crate re-exporting the others behind features.
- A framework-free core in `rachis-api` and `rachis-http`, with axum support
  behind the default `axum` feature.

[Unreleased]: https://github.com/Zunetra/rachis/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/Zunetra/rachis/releases/tag/v0.1.0
