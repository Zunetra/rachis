use rand::RngCore;
use rand::rngs::OsRng;
use sha2::{Digest, Sha256};

use crate::random::to_hex;

// === Opaque tokens

/// 32 random bytes as 64 hex characters, for refresh tokens, invite tokens and API keys.
///
/// Opaque on purpose: it carries no claims to leak. Store only [`hash_token`] of it.
pub fn opaque_token() -> String {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    return to_hex(&bytes);
}

/// SHA-256 of a token as hex, the only form that should reach the database.
///
/// A fast hash is right here: the token is already 256 random bits, so there is nothing to brute-force.
pub fn hash_token(token: &str) -> String {
    return to_hex(&Sha256::digest(token.as_bytes()));
}

/// The first `len` characters, safe to show again so people can tell keys apart in a list.
pub fn token_prefix(token: &str, len: usize) -> String {
    return token.chars().take(len).collect();
}
