//! Encryption for stored secrets.
#![cfg(feature = "seal")]

use rachis_crypto::{KeySource, SealError, SealKeys};

const SECRET: &str = "a-master-secret-of-at-least-32-bytes";
const OLD_SECRET: &str = "an-older-secret-of-at-least-32-bytes";

fn source(secret: &'static str) -> KeySource<'static> {
    return KeySource { secret, salt: "klassivox-mfa-v1", info: "totp-secret" };
}

#[test]
fn values_round_trip_and_never_look_the_same() {
    let keys = SealKeys::new("k2", source(SECRET)).unwrap();
    let sealed = keys.seal(b"totp", b"user-1").unwrap();
    assert!(sealed.starts_with("k2."));
    assert_ne!(sealed, keys.seal(b"totp", b"user-1").unwrap());
    assert_eq!(keys.open(&sealed, b"user-1").unwrap(), b"totp");
}

#[test]
fn altered_values_and_other_contexts_are_refused() {
    let keys = SealKeys::new("k2", source(SECRET)).unwrap();
    let sealed = keys.seal(b"totp", b"user-1").unwrap();
    let last = if sealed.ends_with('0') { "1" } else { "0" };
    let altered = format!("{}{}", &sealed[..sealed.len() - 1], last);
    assert_eq!(keys.open(&sealed, b"user-2"), Err(SealError::Unreadable));
    for value in [altered.as_str(), "k2.", "k2.zz", "k2.00", "", "00"] {
        assert_eq!(keys.open(value, b"user-1"), Err(SealError::Unreadable), "value {:?}", value);
    }
}

#[test]
fn a_rotated_key_still_opens_and_is_reported_as_outdated() {
    let old = SealKeys::new("k1", source(OLD_SECRET)).unwrap();
    let sealed = old.seal(b"totp", b"user-1").unwrap();
    assert_eq!(
        SealKeys::new("k2", source(SECRET)).unwrap().open(&sealed, b"user-1"),
        Err(SealError::UnknownKey("k1".into()))
    );

    let rotated = SealKeys::new("k2", source(SECRET)).unwrap().with_previous("k1", source(OLD_SECRET)).unwrap();
    assert_eq!(rotated.open(&sealed, b"user-1").unwrap(), b"totp");
    assert!(rotated.is_outdated(&sealed));
    assert!(!rotated.is_outdated(&rotated.seal(b"totp", b"user-1").unwrap()));
}

// Klassivox stores hex of the nonce and ciphertext. This value was made with Python's cryptography package in that format.
#[test]
fn a_value_in_klassivox_format_opens() {
    let stored = "000102030405060708090a0b1927f52fb83b5dcab5b41f9ee0cc991e1b8effd70700fa1391e7c6265c2191d9badb8c9a";
    let keys = SealKeys::new("k1", source(SECRET)).unwrap().with_unlabelled(source(SECRET)).unwrap();
    assert_eq!(keys.open(stored, b"ignored").unwrap(), b"12345678901234567890");
    assert!(keys.is_outdated(stored));
}

#[test]
fn bad_setup_is_refused() {
    assert_eq!(SealKeys::new("k1", source("short")).err(), Some(SealError::ShortSecret));
    for key_id in ["", "a.b", "a b"] {
        assert_eq!(SealKeys::new(key_id, source(SECRET)).err(), Some(SealError::KeyId(key_id.into())));
    }
    let repeated = SealKeys::new("k1", source(SECRET)).unwrap().with_previous("k1", source(OLD_SECRET));
    assert_eq!(repeated.err(), Some(SealError::KeyId("k1".into())));
}
