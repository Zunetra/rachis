//! Encryption for secrets the app must be able to read back.

use rand::RngCore;
use rand::rngs::OsRng;
use ring::aead::{Aad, CHACHA20_POLY1305, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};
use ring::hkdf::{HKDF_SHA256, Salt};

use crate::random::{decode_hex, to_hex};

const MIN_SECRET_BYTES: usize = 32;

// === Errors

/// Why a value could not be sealed or opened. Never the caller's fault, so it maps to a 500.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SealError {
    /// The master secret is under 32 bytes.
    #[error("a sealing secret must be at least 32 bytes")]
    ShortSecret,
    /// A key id is empty, already used, or has characters other than letters, digits, `-` and `_`.
    #[error("unusable key id {0:?}")]
    KeyId(String),
    /// The value was sealed with a key that is not configured.
    #[error("no key {0:?} is configured")]
    UnknownKey(String),
    /// The value is damaged, altered, or was sealed for another context.
    #[error("the sealed value could not be opened")]
    Unreadable,
    /// Encryption failed.
    #[error("the value could not be sealed")]
    Failed,
}

#[cfg(feature = "api")]
impl From<SealError> for rachis_api::ApiError {
    fn from(err: SealError) -> Self {
        return rachis_api::ApiError::internal(err);
    }
}

// === SealKeys

/// Where one key comes from: HKDF-SHA256 of a master secret with two labels.
///
/// The labels give every purpose its own key from one secret. Changing the secret or either
/// label makes a different key, so keep them exactly as they were for values already stored.
#[derive(Clone, Copy)]
pub struct KeySource<'a> {
    /// The master secret, at least 32 bytes.
    pub secret: &'a str,
    /// The HKDF salt, such as `my-app-mfa-v1`.
    pub salt: &'a str,
    /// The HKDF info, naming what the key is for, such as `totp-secret`.
    pub info: &'a str,
}

/// Encrypts with ChaCha20-Poly1305 under a named key, and decrypts with any configured one.
///
/// Sealed values are text: `<key id>.<hex>`. To rotate, build with the new key and add the old
/// one with [`with_previous`](SealKeys::with_previous), then seal old values again over time.
#[derive(Clone)]
pub struct SealKeys {
    current: (String, LessSafeKey),
    previous: Vec<(String, LessSafeKey)>,
    unlabelled: Option<LessSafeKey>,
}

impl SealKeys {
    /// Seals with this key.
    pub fn new(key_id: &str, source: KeySource<'_>) -> Result<Self, SealError> {
        check_key_id(key_id)?;
        return Ok(SealKeys {
            current: (key_id.to_string(), derive_key(source)?),
            previous: Vec::new(),
            unlabelled: None,
        });
    }

    /// Also opens values sealed with an older key, but never seals with it.
    pub fn with_previous(mut self, key_id: &str, source: KeySource<'_>) -> Result<Self, SealError> {
        check_key_id(key_id)?;
        if self.find(key_id).is_some() {
            return Err(SealError::KeyId(key_id.to_string()));
        }
        self.previous.push((key_id.to_string(), derive_key(source)?));
        return Ok(self);
    }

    /// Also opens values stored before rachis: bare hex with no key id and no context.
    pub fn with_unlabelled(mut self, source: KeySource<'_>) -> Result<Self, SealError> {
        self.unlabelled = Some(derive_key(source)?);
        return Ok(self);
    }

    /// Encrypts `plaintext`.
    ///
    /// `context` is not secret and not stored, but [`open`](SealKeys::open) needs the same one.
    /// Use the owner's id, so a value copied onto someone else's row cannot be opened there.
    pub fn seal(&self, plaintext: &[u8], context: &[u8]) -> Result<String, SealError> {
        let (key_id, key) = &self.current;
        let mut nonce = [0u8; NONCE_LEN];
        OsRng.fill_bytes(&mut nonce);
        let mut sealed = plaintext.to_vec();
        key.seal_in_place_append_tag(Nonce::assume_unique_for_key(nonce), Aad::from(context), &mut sealed)
            .map_err(|_| SealError::Failed)?;
        return Ok(format!("{}.{}{}", key_id, to_hex(&nonce), to_hex(&sealed)));
    }

    /// Decrypts a value made by [`seal`](SealKeys::seal) with the same `context`.
    pub fn open(&self, sealed: &str, context: &[u8]) -> Result<Vec<u8>, SealError> {
        return match sealed.split_once('.') {
            Some((key_id, value)) => {
                let key = self.find(key_id).ok_or_else(|| SealError::UnknownKey(key_id.to_string()))?;
                open_with(key, value, context)
            }
            None => {
                let key = self.unlabelled.as_ref().ok_or(SealError::Unreadable)?;
                open_with(key, sealed, &[])
            }
        };
    }

    /// Whether a value should be sealed again, because it is not under the current key.
    pub fn is_outdated(&self, sealed: &str) -> bool {
        return sealed.split_once('.').is_none_or(|(key_id, _)| key_id != self.current.0);
    }

    fn find(&self, key_id: &str) -> Option<&LessSafeKey> {
        return std::iter::once(&self.current).chain(&self.previous).find(|(id, _)| id == key_id).map(|(_, key)| key);
    }
}

// === Helpers

fn check_key_id(key_id: &str) -> Result<(), SealError> {
    let usable = !key_id.is_empty() && key_id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'));
    if !usable {
        return Err(SealError::KeyId(key_id.to_string()));
    }
    return Ok(());
}

fn derive_key(source: KeySource<'_>) -> Result<LessSafeKey, SealError> {
    if source.secret.len() < MIN_SECRET_BYTES {
        return Err(SealError::ShortSecret);
    }
    let extracted = Salt::new(HKDF_SHA256, source.salt.as_bytes()).extract(source.secret.as_bytes());
    let info = [source.info.as_bytes()];
    let expanded = extracted.expand(&info, &CHACHA20_POLY1305).map_err(|_| SealError::Failed)?;
    return Ok(LessSafeKey::new(UnboundKey::from(expanded)));
}

fn open_with(key: &LessSafeKey, value: &str, context: &[u8]) -> Result<Vec<u8>, SealError> {
    let bytes = decode_hex(value).ok_or(SealError::Unreadable)?;
    let (nonce, sealed) = bytes.split_at_checked(NONCE_LEN).ok_or(SealError::Unreadable)?;
    let nonce = Nonce::try_assume_unique_for_key(nonce).map_err(|_| SealError::Unreadable)?;
    let mut opened = sealed.to_vec();
    let plaintext = key.open_in_place(nonce, Aad::from(context), &mut opened).map_err(|_| SealError::Unreadable)?;
    return Ok(plaintext.to_vec());
}
