//! Email, SMS, payment and storage provider traits for Rust web backends.
//!
//! Providers are adapters, never core: handlers depend on a trait, and the app picks the
//! implementation at startup. Every trait has a `Log*` implementation that logs instead of
//! calling out, so flows work end to end with no external service.
//!
//! The `Log*` providers write OTP codes and message bodies to the logs. Refuse them in
//! production when building app state; that check is app policy, so it lives in the app.
//!
//! Concrete providers sit behind features: `mailtrap`, `termii`, `paystack`, `r2` and
//! `local`.
// The README is the guide. Including it here puts it on docs.rs and compiles its examples as doctests.
#![cfg_attr(all(feature = "local", feature = "mailtrap", feature = "paystack", feature = "r2", feature = "termii"), doc = include_str!("../README.md"))]

pub mod email;
mod error;
#[cfg(any(feature = "mailtrap", feature = "paystack", feature = "termii"))]
mod http;
pub mod payment;
mod receipt;
pub mod sms;
pub mod storage;

pub use email::{EmailError, EmailProvider, LogEmailProvider};
pub use error::ProviderError;
pub use payment::{LogPaymentProvider, PaymentError, PaymentInit, PaymentProvider};
pub use receipt::SendReceipt;
pub use sms::{LogNotificationProvider, NotificationError, NotificationProvider};
pub use storage::{ContentDisposition, LogStorageProvider, PUBLIC_CACHE_CONTROL, StorageError, StorageProvider};
#[cfg(feature = "local")]
pub use storage::{LinkError, LinkQuery, LocalStorageProvider};
