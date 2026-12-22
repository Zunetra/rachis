//! HMAC signatures for webhooks sent and received.

use std::time::Duration;

use hmac::{Hmac, Mac};
use sha2::{Sha256, Sha512};

use crate::random::to_hex;

// === Signing webhooks

/// Why a webhook was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum WebhookError {
    /// The header is not `t=<unix seconds>,v1=<hex>`.
    #[error("the signature header is malformed")]
    Malformed,
    /// No secret produces this signature for this body.
    #[error("the signature does not match")]
    Mismatch,
    /// The signature is right but the timestamp is too far from now, so this may be a replay.
    #[error("the timestamp is outside the allowed window")]
    Stale,
}

/// The signature header for a webhook: `t=<timestamp>,v1=<hex>`.
///
/// HMAC-SHA256 over the timestamp, a dot and the exact bytes of `body`. `timestamp` is unix seconds.
/// Sign again with a fresh timestamp on every retry, or a late one is refused as stale.
pub fn sign_webhook(secret: &str, timestamp: u64, body: &[u8]) -> String {
    return format!("t={},v1={}", timestamp, hmac_sha256_hex(secret, &signed_content(timestamp, body)));
}

/// Checks a header made by [`sign_webhook`] against the raw, unparsed `body`.
///
/// Passing several `secrets` accepts any of them, so one can be rotated without losing webhooks.
/// `now` is unix seconds, and five minutes is a sensible `tolerance`. Webhooks can arrive more
/// than once inside that window, so the receiver must still ignore an event it has already handled.
pub fn verify_webhook(
    secrets: &[&str],
    header: &str,
    body: &[u8],
    now: u64,
    tolerance: Duration,
) -> Result<(), WebhookError> {
    let mut timestamp: Option<u64> = None;
    let mut signatures: Vec<&str> = Vec::new();
    for part in header.split(',') {
        match part.trim().split_once('=') {
            Some(("t", value)) => timestamp = Some(value.parse().map_err(|_| WebhookError::Malformed)?),
            Some(("v1", value)) => signatures.push(value),
            Some(_) => {}
            None => return Err(WebhookError::Malformed),
        }
    }
    let timestamp = timestamp.ok_or(WebhookError::Malformed)?;
    if signatures.is_empty() {
        return Err(WebhookError::Malformed);
    }

    let content = signed_content(timestamp, body);
    let matches =
        secrets.iter().any(|secret| signatures.iter().any(|signature| verify_hmac_sha256(secret, &content, signature)));
    if !matches {
        return Err(WebhookError::Mismatch);
    }
    if now.abs_diff(timestamp) > tolerance.as_secs() {
        return Err(WebhookError::Stale);
    }
    return Ok(());
}

fn signed_content(timestamp: u64, body: &[u8]) -> Vec<u8> {
    let mut content = format!("{}.", timestamp).into_bytes();
    content.extend_from_slice(body);
    return content;
}

// === Plain HMAC

/// HMAC-SHA256 of `message` as hex.
pub fn hmac_sha256_hex(secret: &str, message: &[u8]) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("HMAC takes a key of any length");
    mac.update(message);
    return to_hex(&mac.finalize().into_bytes());
}

/// Whether `signature`, as hex, is the HMAC-SHA256 of `message`. Compares in constant time.
///
/// For providers that sign only the raw body, such as Mailtrap.
pub fn verify_hmac_sha256(secret: &str, message: &[u8], signature: &str) -> bool {
    let (Some(expected), Ok(mut mac)) = (decode_hex(signature), Hmac::<Sha256>::new_from_slice(secret.as_bytes()))
    else {
        return false;
    };
    mac.update(message);
    return mac.verify_slice(&expected).is_ok();
}

/// [`verify_hmac_sha256`] with SHA-512, as Paystack signs.
pub fn verify_hmac_sha512(secret: &str, message: &[u8], signature: &str) -> bool {
    let (Some(expected), Ok(mut mac)) = (decode_hex(signature), Hmac::<Sha512>::new_from_slice(secret.as_bytes()))
    else {
        return false;
    };
    mac.update(message);
    return mac.verify_slice(&expected).is_ok();
}

fn decode_hex(input: &str) -> Option<Vec<u8>> {
    if !input.len().is_multiple_of(2) {
        return None;
    }
    let mut decoded = Vec::with_capacity(input.len() / 2);
    for pair in input.as_bytes().chunks(2) {
        let high = (pair[0] as char).to_digit(16)?;
        let low = (pair[1] as char).to_digit(16)?;
        decoded.push(((high << 4) | low) as u8);
    }
    return Some(decoded);
}
