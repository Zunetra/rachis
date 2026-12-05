use argon2::Argon2;
use argon2::password_hash::rand_core::OsRng;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use sha2::{Digest, Sha256};
use tokio::sync::OnceCell;

// === CryptoError

/// A hashing failure. Never the client's fault, so it maps to a 500.
#[derive(Debug, thiserror::Error)]
pub enum CryptoError {
    /// Argon2 rejected the input or a stored hash was malformed.
    #[error("password hashing failure: {0}")]
    Hash(String),
    /// The blocking task running the hash panicked or was cancelled.
    #[error("hashing task failed: {0}")]
    Task(String),
}

#[cfg(feature = "api")]
impl From<CryptoError> for rachis_api::ApiError {
    fn from(err: CryptoError) -> Self {
        return rachis_api::ApiError::internal(err);
    }
}

// === Secret hashing

/// Argon2 hash of a secret such as a password or OTP code.
///
/// Runs on tokio's blocking pool, because Argon2 is deliberately slow.
pub async fn hash_secret(secret: &str) -> Result<String, CryptoError> {
    let secret = secret.to_string();
    return tokio::task::spawn_blocking(move || {
        let salt = SaltString::generate(&mut OsRng);
        Argon2::default().hash_password(secret.as_bytes(), &salt).map(|hash| hash.to_string())
    })
    .await
    .map_err(|err| CryptoError::Task(err.to_string()))?
    .map_err(|err| CryptoError::Hash(err.to_string()));
}

/// Whether `secret` matches an Argon2 `hash`. Also runs on the blocking pool.
pub async fn verify_secret(secret: &str, hash: &str) -> Result<bool, CryptoError> {
    let secret = secret.to_string();
    let hash = hash.to_string();
    return tokio::task::spawn_blocking(move || {
        let parsed = PasswordHash::new(&hash)?;
        Ok::<bool, argon2::password_hash::Error>(Argon2::default().verify_password(secret.as_bytes(), &parsed).is_ok())
    })
    .await
    .map_err(|err| CryptoError::Task(err.to_string()))?
    .map_err(|err| CryptoError::Hash(err.to_string()));
}

/// Spends one full verification against a throwaway hash.
///
/// Call it when a login matches no account, so an unknown email takes as long as a
/// wrong password and response timing cannot reveal which accounts exist.
pub async fn burn_verification_time(secret: &str) {
    static DUMMY_HASH: OnceCell<String> = OnceCell::const_new();
    let hash =
        DUMMY_HASH.get_or_init(|| async { hash_secret("rachis-timing-equaliser").await.unwrap_or_default() }).await;
    let _ = verify_secret(secret, hash).await;
}

// === Constant-time comparison

/// Constant-time equality for a shared secret compared directly, such as a proxy secret.
///
/// Both sides are hashed first, so the loop is fixed-length and length leaks nothing either.
pub fn secure_eq(a: &str, b: &str) -> bool {
    let a_hash = Sha256::digest(a.as_bytes());
    let b_hash = Sha256::digest(b.as_bytes());
    let mut diff: u8 = 0;
    for (x, y) in a_hash.iter().zip(b_hash.iter()) {
        diff |= x ^ y;
    }
    return diff == 0;
}
