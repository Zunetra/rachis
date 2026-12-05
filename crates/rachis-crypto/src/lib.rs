//! Hashing, constant-time comparison and opaque token helpers for Rust web backends.
//!
//! - [`hash_secret`], [`verify_secret`] and [`burn_verification_time`]: Argon2 for anything stored that must not be readable.
//! - [`opaque_token`], [`hash_token`] and [`token_prefix`]: random bearer tokens kept only as a SHA-256 at rest.
//! - [`secure_eq`]: constant-time comparison of two shared secrets.
//! - [`numeric_code`], [`random_hex`], [`random_from_alphabet`] and [`generate_temp_password`]: codes people type.

mod random;
mod secret;
mod token;

pub use random::{
    UNAMBIGUOUS_MIXED, UNAMBIGUOUS_UPPER, generate_temp_password, numeric_code, random_from_alphabet, random_hex,
};
pub use secret::{CryptoError, burn_verification_time, hash_secret, secure_eq, verify_secret};
pub use token::{hash_token, opaque_token, token_prefix};
