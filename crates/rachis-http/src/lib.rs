//! Standard middleware stack and request helpers for Rust web backends.
//!
//! The core has no framework dependency: [`ClientIp::resolve`], [`ClientType::from_header`],
//! [`cookies::build_set_cookie`], [`cookies::find_cookie`] and [`HttpConfig`] work on plain values.
//! The `axum` feature (on by default) adds:
//!
//! - [`apply`]: request ids, tracing, timeout, body limits, security headers, CORS,
//!   and JSON error bodies for the errors axum and tower-http produce themselves.
//! - `FromRequestParts` for [`ClientIp`] and [`ClientType`], and [`user_agent`].
//! - `HeaderMap` versions of the cookie helpers.
//!
//! The `server` feature adds `serve`, `serve_until`, `shutdown_signal` and `init_tracing`.

#[cfg(feature = "axum")]
mod axum;
mod client;
#[cfg_attr(not(feature = "axum"), allow(dead_code))]
mod config;
pub mod cookies;
// Its rules are only called by an adapter.
#[cfg_attr(not(feature = "axum"), allow(dead_code))]
mod errors;
#[cfg(feature = "server")]
mod server;

#[cfg(feature = "axum")]
pub use self::axum::{apply, user_agent};
pub use client::{CLIENT_TYPE_HEADER, ClientIp, ClientType, ProxyTrust, truncate_user_agent};
pub use config::{CorsConfig, HttpConfig, REQUEST_ID_HEADER, RouteLimits};
#[cfg(feature = "server")]
pub use server::{init_tracing, serve, serve_until, shutdown_signal};
