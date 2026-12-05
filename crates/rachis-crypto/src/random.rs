use rand::Rng;
use rand::rngs::OsRng;

// === Alphabets

/// Uppercase letters and digits without I, O, 0 and 1, for codes read aloud, such as referral codes.
pub const UNAMBIGUOUS_UPPER: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

/// Mixed case, digits and symbols without I, O, l, o, 0 and 1, for passwords typed from a screen.
pub const UNAMBIGUOUS_MIXED: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnpqrstuvwxyz23456789!@#$%^&*";

const TEMP_PASSWORD_SYMBOLS: &str = "!@#$%^&*";
const TEMP_PASSWORD_LENGTH: usize = 16;

// === Codes

/// A zero-padded numeric code such as an OTP. `digits` is clamped to 1..=18.
pub fn numeric_code(digits: u32) -> String {
    let digits = digits.clamp(1, 18);
    let value: u64 = OsRng.gen_range(0..10u64.pow(digits));
    return format!("{:0width$}", value, width = digits as usize);
}

/// `bytes` random bytes as hex, such as a step-up token.
pub fn random_hex(bytes: usize) -> String {
    let buffer: Vec<u8> = (0..bytes).map(|_| OsRng.r#gen::<u8>()).collect();
    return to_hex(&buffer);
}

/// `len` characters drawn uniformly from `alphabet`, with no modulo bias.
///
/// Returns an empty string for an empty alphabet.
pub fn random_from_alphabet(alphabet: &[u8], len: usize) -> String {
    if alphabet.is_empty() {
        return String::new();
    }
    return (0..len).map(|_| alphabet[OsRng.gen_range(0..alphabet.len())] as char).collect();
}

/// A 16-character one-time password with at least one uppercase letter, digit and symbol.
///
/// The whole string is redrawn when a class is missing, so no class sits at a known position.
pub fn generate_temp_password() -> String {
    loop {
        let candidate = random_from_alphabet(UNAMBIGUOUS_MIXED, TEMP_PASSWORD_LENGTH);
        let has_upper = candidate.chars().any(|c| c.is_ascii_uppercase());
        let has_digit = candidate.chars().any(|c| c.is_ascii_digit());
        let has_symbol = candidate.chars().any(|c| TEMP_PASSWORD_SYMBOLS.contains(c));
        if has_upper && has_digit && has_symbol {
            return candidate;
        }
    }
}

// === Helpers

pub(crate) fn to_hex(bytes: &[u8]) -> String {
    return bytes.iter().map(|b| format!("{:02x}", b)).collect();
}
