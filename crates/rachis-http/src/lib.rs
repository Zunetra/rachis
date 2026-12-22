//! Standard middleware stack and request helpers for Rust web backends.
//!
//! The core has no framework dependency: [`ClientIp::resolve`], [`ClientType::from_header`],
//! [`cookies::build_set_cookie`], [`cookies::find_cookie`] and [`HttpConfig`] work on plain values.
//! The `axum` feature adds:
//!
//! - [`apply`]: request ids, tracing, timeout, body limits, security headers, CORS,
//!   and JSON error bodies for the errors axum and tower-http produce themselves.
//! - `FromRequestParts` for [`ClientIp`] and [`ClientType`], and [`user_agent`].
//! - `HeaderMap` versions of the cookie helpers.
//!
//! The `actix` feature adds the same for actix-web, in the `actix` module.
//!
//! The `server` feature adds `shutdown_signal` and `init_tracing`, plus `serve` and `serve_until` with `axum`.
// The README is the guide. Including it here puts it on docs.rs and compiles its examples as doctests.
#![cfg_attr(all(feature = "actix", feature = "axum", feature = "server"), doc = include_str!("../README.md"))]

#[cfg(feature = "actix")]
pub mod actix;
#[cfg(feature = "axum")]
mod axum;
mod client;
#[cfg_attr(not(any(feature = "actix", feature = "axum")), allow(dead_code))]
mod config;
pub mod cookies;
// Its rules are only called by an adapter.
#[cfg_attr(not(any(feature = "actix", feature = "axum")), allow(dead_code))]
mod errors;
#[cfg(all(feature = "axum", feature = "server"))]
mod serve;
#[cfg(feature = "server")]
mod server;

#[cfg(feature = "axum")]
pub use self::axum::{apply, user_agent};
pub use client::{CLIENT_TYPE_HEADER, ClientIp, ClientType, ProxyTrust, truncate_user_agent};
pub use config::{CorsConfig, HttpConfig, REQUEST_ID_HEADER, RouteLimits};
#[cfg(all(feature = "axum", feature = "server"))]
pub use serve::{serve, serve_until};
#[cfg(feature = "server")]
pub use server::{init_tracing, shutdown_signal};
