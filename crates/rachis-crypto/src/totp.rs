//! Authenticator app codes (RFC 6238) and recovery codes.

use hmac::{Hmac, Mac};
use rand::RngCore;
use rand::rngs::OsRng;
use sha1::Sha1;

use crate::random::random_from_alphabet;
use crate::secret::secure_eq;

const STEP_SECS: u64 = 30;
const DIGITS: usize = 6;
const SECRET_BYTES: usize = 20;
const BASE32: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

const RECOVERY_ALPHABET: &[u8] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const RECOVERY_CHARS: usize = 10;

// === TotpSecret

/// The secret an authenticator app shares with the server.
///
/// Anyone holding it can make codes, so store it encrypted. Feature `seal` does that.
#[derive(Clone, PartialEq, Eq)]
pub struct TotpSecret(Vec<u8>);

impl TotpSecret {
    /// A new random secret.
    pub fn generate() -> Self {
        let mut bytes = vec![0u8; SECRET_BYTES];
        OsRng.fill_bytes(&mut bytes);
        return TotpSecret(bytes);
    }

    /// A secret read back from storage.
    pub fn from_bytes(bytes: Vec<u8>) -> Self {
        return TotpSecret(bytes);
    }

    /// The raw bytes to encrypt and store.
    pub fn as_bytes(&self) -> &[u8] {
        return &self.0;
    }

    /// The secret as base32, for typing into an app that cannot scan.
    pub fn to_base32(&self) -> String {
        let mut encoded = String::with_capacity(self.0.len().div_ceil(5) * 8);
        let mut buffer: u32 = 0;
        let mut bits = 0;
        for byte in &self.0 {
            buffer = (buffer << 8) | u32::from(*byte);
            bits += 8;
            while bits >= 5 {
                bits -= 5;
                encoded.push(BASE32[((buffer >> bits) & 31) as usize] as char);
            }
        }
        if bits > 0 {
            encoded.push(BASE32[((buffer << (5 - bits)) & 31) as usize] as char);
        }
        return encoded;
    }

    /// The `otpauth://` link to show as a QR code. `account` is usually the person's email.
    pub fn otpauth_url(&self, issuer: &str, account: &str) -> String {
        let issuer = percent_encode(issuer);
        return format!(
            "otpauth://totp/{}:{}?secret={}&issuer={}&algorithm=SHA1&digits={}&period={}",
            issuer,
            percent_encode(account),
            self.to_base32(),
            issuer,
            DIGITS,
            STEP_SECS
        );
    }

    /// Checks a code and returns its time step, or `None` when it is wrong or already used.
    ///
    /// Store the step and pass it back as `last_used_step`, so one code never works twice. Store it
    /// with a condition, such as `WHERE last_used_step < $1`, so two requests at once cannot both win.
    /// One step either side of `now`, in unix seconds, is allowed for a clock that drifts.
    /// Limit attempts too: six digits can be guessed.
    pub fn verify(&self, code: &str, now: u64, last_used_step: Option<u64>) -> Option<u64> {
        let entered: String = code.chars().filter(|c| !c.is_whitespace()).collect();
        let current = now / STEP_SECS;
        return (current.saturating_sub(1)..=current + 1)
            .filter(|step| last_used_step.is_none_or(|last| *step > last))
            .find(|step| secure_eq(&self.code_at(*step), &entered));
    }

    fn code_at(&self, step: u64) -> String {
        let mut mac = Hmac::<Sha1>::new_from_slice(&self.0).expect("HMAC takes a key of any length");
        mac.update(&step.to_be_bytes());
        let digest = mac.finalize().into_bytes();
        let offset = usize::from(digest[digest.len() - 1] & 0x0f);
        let value =
            u32::from_be_bytes([digest[offset] & 0x7f, digest[offset + 1], digest[offset + 2], digest[offset + 3]]);
        return format!("{:0width$}", value % 10u32.pow(DIGITS as u32), width = DIGITS);
    }
}

fn percent_encode(text: &str) -> String {
    return text
        .bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => (byte as char).to_string(),
            _ => format!("%{:02X}", byte),
        })
        .collect();
}

// === Recovery codes

/// `count` single-use codes such as `7KQ2M-X9T4B`, for when the authenticator is lost.
///
/// Show them once and store only [`hash_token`](crate::hash_token) of each.
pub fn generate_recovery_codes(count: usize) -> Vec<String> {
    return (0..count).map(|_| group(&random_from_alphabet(RECOVERY_ALPHABET, RECOVERY_CHARS))).collect();
}

/// What someone typed, in the form that was hashed: capitals, with the dash.
///
/// The alphabet has no I, L or O, so those are read as the digits they look like.
pub fn normalize_recovery_code(typed: &str) -> String {
    let compact: String = typed
        .to_ascii_uppercase()
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| match c {
            'I' | 'L' => '1',
            'O' => '0',
            other => other,
        })
        .collect();
    return group(&compact);
}

fn group(compact: &str) -> String {
    if compact.len() != RECOVERY_CHARS {
        return compact.to_string();
    }
    return format!("{}-{}", &compact[..5], &compact[5..]);
}
