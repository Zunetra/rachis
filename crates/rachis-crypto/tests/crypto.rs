//! Hashing, tokens and generated codes.

use rachis_crypto::*;

// === Secrets

#[tokio::test]
async fn hash_and_verify_round_trip() {
    let hash = hash_secret("correct horse").await.unwrap();
    assert!(hash.starts_with("$argon2"));
    assert!(verify_secret("correct horse", &hash).await.unwrap());
    assert!(!verify_secret("wrong horse", &hash).await.unwrap());
}

#[tokio::test]
async fn a_malformed_hash_is_an_error_not_a_match() {
    assert!(verify_secret("anything", "not-a-hash").await.is_err());
}

#[tokio::test]
async fn burning_time_completes_without_a_real_account() {
    burn_verification_time("whatever").await;
    burn_verification_time("whatever again").await;
}

#[cfg(feature = "api")]
#[test]
fn crypto_errors_become_500s() {
    let err: rachis_api::ApiError = CryptoError::Hash("boom".into()).into();
    assert_eq!(err.status_code(), 500);
}

#[test]
fn secure_eq_compares_whole_values() {
    assert!(secure_eq("secret", "secret"));
    assert!(!secure_eq("secret", "secre"));
    assert!(!secure_eq("secret", "secret-but-longer"));
}

// === Tokens

#[test]
fn opaque_tokens_are_64_hex_and_unique() {
    let first = opaque_token();
    assert_eq!(first.len(), 64);
    assert!(first.chars().all(|c| c.is_ascii_hexdigit()));
    assert_ne!(first, opaque_token());
}

#[test]
fn hash_token_is_stable_sha256() {
    assert_eq!(hash_token("abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    assert_eq!(token_prefix("abcdefghij", 8), "abcdefgh");
}

// === Codes

#[test]
fn numeric_codes_keep_leading_zeros() {
    for _ in 0..200 {
        let code = numeric_code(6);
        assert_eq!(code.len(), 6);
        assert!(code.chars().all(|c| c.is_ascii_digit()));
    }
}

#[test]
fn alphabet_codes_use_only_the_alphabet() {
    let code = random_from_alphabet(UNAMBIGUOUS_UPPER, 8);
    assert_eq!(code.len(), 8);
    assert!(code.bytes().all(|b| UNAMBIGUOUS_UPPER.contains(&b)));
    assert_eq!(random_from_alphabet(b"", 8), "");
    assert_eq!(random_hex(16).len(), 32);
}

#[test]
fn temp_passwords_have_every_class() {
    for _ in 0..50 {
        let password = generate_temp_password();
        assert_eq!(password.len(), 16);
        assert!(password.chars().any(|c| c.is_ascii_uppercase()));
        assert!(password.chars().any(|c| c.is_ascii_digit()));
        assert!(password.chars().any(|c| "!@#$%^&*".contains(c)));
    }
}
