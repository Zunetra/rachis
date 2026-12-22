//! Hashing, constant-time comparison and opaque token helpers for Rust web backends.
//!
//! - [`hash_secret`], [`verify_secret`] and [`burn_verification_time`]: Argon2 for anything stored that must not be readable.
//! - [`opaque_token`], [`hash_token`] and [`token_prefix`]: random bearer tokens kept only as a SHA-256 at rest.
//! - [`secure_eq`]: constant-time comparison of two shared secrets.
//! - [`numeric_code`], [`random_hex`], [`random_from_alphabet`] and [`generate_temp_password`]: codes people type.
//! - Feature `jwt`: `JwtKeys`, signed tokens carrying the app's own claims.
//! - Feature `totp`: `TotpSecret` for authenticator apps, and recovery codes.
//! - Feature `seal`: `SealKeys`, encryption for secrets the app must read back.
//! - Feature `webhook`: `sign_webhook`, `verify_webhook` and plain HMAC checks.
// The README is the guide. Including it here puts it on docs.rs and compiles its examples as doctests.
#![cfg_attr(all(feature = "jwt", feature = "seal", feature = "totp", feature = "webhook"), doc = include_str!("../README.md"))]

#[cfg(feature = "jwt")]
mod jwt;
mod random;
#[cfg(feature = "seal")]
mod seal;
mod secret;
mod token;
#[cfg(feature = "totp")]
mod totp;
#[cfg(feature = "webhook")]
mod webhook;

#[cfg(feature = "jwt")]
pub use jwt::{JwtError, JwtKeys, VerifiedToken};
pub use random::{
    UNAMBIGUOUS_MIXED, UNAMBIGUOUS_UPPER, generate_temp_password, numeric_code, random_from_alphabet, random_hex,
};
#[cfg(feature = "seal")]
pub use seal::{KeySource, SealError, SealKeys};
pub use secret::{CryptoError, burn_verification_time, hash_secret, secure_eq, verify_secret};
pub use token::{hash_token, opaque_token, token_prefix};
#[cfg(feature = "totp")]
pub use totp::{TotpSecret, generate_recovery_codes, normalize_recovery_code};
#[cfg(feature = "webhook")]
pub use webhook::{
    WebhookError, hmac_sha256_hex, sign_webhook, verify_hmac_sha256, verify_hmac_sha512, verify_webhook,
};
