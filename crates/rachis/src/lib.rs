//! The shared backbone for Rust web backends, for actix-web and axum.
//!
//! Nothing is on by default. Turn on a framework and the modules you use:
//!
//! | Feature | Module | Crate |
//! | --- | --- | --- |
//! | `actix` or `axum` | [`api`] and [`http`], with that framework's adapter | |
//! | `api` | [`api`] | `rachis-api` |
//! | `http` | [`http`] | `rachis-http` |
//! | `crypto` | [`crypto`] | `rachis-crypto` |
//! | `ratelimit` | [`ratelimit`] | `rachis-ratelimit` |
//! | `providers` | [`providers`] | `rachis-providers` |
//! | `pg` | [`pg`] | `rachis-pg` |
//!
//! Each module's own page is a full guide with examples.
//!
//! `full` turns on every module except `pg`, and no framework. Each crate's own features are passed
//! through under the same name: `sqlx`, `argon2`, `jwt`, `webhook`, `totp`, `seal`, `server`, `openapi`,
//! `redis`, `mailtrap`, `termii`, `paystack`, `r2` and `local`.
#![cfg_attr(all(feature = "actix", feature = "axum", feature = "server"), doc = include_str!("../README.md"))]

#[cfg(feature = "api")]
pub use rachis_api as api;
#[cfg(feature = "crypto")]
pub use rachis_crypto as crypto;
#[cfg(feature = "http")]
pub use rachis_http as http;
#[cfg(feature = "pg")]
pub use rachis_pg as pg;
#[cfg(feature = "providers")]
pub use rachis_providers as providers;
#[cfg(feature = "ratelimit")]
pub use rachis_ratelimit as ratelimit;

// Compiles the repository README's examples as doctests, so they cannot go stale.
#[cfg(all(
    doctest,
    feature = "actix",
    feature = "axum",
    feature = "full",
    feature = "jwt",
    feature = "local",
    feature = "pg",
    feature = "seal",
    feature = "server",
    feature = "sqlx",
    feature = "totp",
    feature = "webhook"
))]
#[doc = include_str!("../../../README.md")]
struct RepositoryReadme;
