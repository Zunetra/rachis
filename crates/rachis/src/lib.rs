//! The shared backbone for Rust web backends.
//!
//! Re-exports the rachis crates behind features. `api` and `http` are on by default.
//!
//! | Feature | Module | Crate |
//! | --- | --- | --- |
//! | `api` | [`api`] | `rachis-api` |
//! | `http` | [`http`] | `rachis-http` |
//! | `crypto` | [`crypto`] | `rachis-crypto` |
//! | `ratelimit` | [`ratelimit`] | `rachis-ratelimit` |
//! | `providers` | [`providers`] | `rachis-providers` |
//! | `pg` | [`pg`] | `rachis-pg` |
//!
//! `axum` (default) adds the axum adapter to `api` and `http`; without it you get the
//! framework-free core. `full` turns on every module except `pg`, plus `axum`. Each crate's own features are passed through under the same
//! name: `sqlx`, `argon2`, `jwt`, `webhook`, `totp`, `seal`, `server`, `openapi`, `redis`, `mailtrap`, `termii`, `paystack`, `r2` and `local`.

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
