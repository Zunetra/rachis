//! Shared HTTP error and response envelope shapes for Rust web backends.
//!
//! - [`ApiError`]: every 4xx and 5xx, rendered as `{ message, success: false, code?, data?, fields? }`.
//! - [`ApiResponse`] and [`ApiEnvelope`]: every 2xx, rendered as `{ message, data, success: true }`.
//! - [`ApiRedirect`]: every 3xx, with no body.
//! - [`PageQuery`] and [`Page`]: cursor pages for list endpoints.
//! - `DbError` and `DbResultExt`, behind `sqlx`: the right answer for each database error.
//!
//! 1xx is not covered: hyper sends `100 Continue` and `101 Switching Protocols` itself.
//!
//! The core has no framework dependency: each type's `render` method reduces it to a
//! status code, headers and body. Framework adapters only translate that result.
//! The `axum` feature adds `IntoResponse` for every type, and the `actix`
//! feature adds `ResponseError` and `Responder`.
// The README is the guide. Including it here puts it on docs.rs and compiles its examples as doctests.
#![cfg_attr(all(feature = "actix", feature = "axum", feature = "sqlx"), doc = include_str!("../README.md"))]

#[cfg(feature = "actix")]
pub mod actix;
#[cfg(feature = "axum")]
pub mod axum;
pub mod codes;
#[cfg(feature = "sqlx")]
mod db;
mod error;
mod page;
mod redirect;
mod success;

#[cfg(feature = "sqlx")]
pub use db::{DbError, DbResultExt};
pub use error::{
    ApiError, ErrorBody, INTERNAL_ERROR_MESSAGE, INVALID_CREDENTIALS_MESSAGE, RATE_LIMITED_MESSAGE, RenderedError,
};
pub use page::{Page, PageQuery, PageRequest};
pub use redirect::ApiRedirect;
pub use success::{ApiEnvelope, ApiResponse, RenderedResponse};
