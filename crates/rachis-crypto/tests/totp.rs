//! Authenticator and recovery codes.
#![cfg(feature = "totp")]

use rachis_crypto::{TotpSecret, generate_recovery_codes, normalize_recovery_code};

fn rfc_secret() -> TotpSecret {
    return TotpSecret::from_bytes(b"12345678901234567890".to_vec());
}

// RFC 6238 appendix B, SHA-1 rows, cut to the last six digits.
#[test]
fn codes_match_the_published_values() {
    let published = [
        (59, "287082"),
        (1_111_111_109, "081804"),
        (1_111_111_111, "050471"),
        (1_234_567_890, "005924"),
        (2_000_000_000, "279037"),
        (20_000_000_000, "353130"),
    ];
    for (now, code) in published {
        assert_eq!(rfc_secret().verify(code, now, None), Some(now / 30), "at {}", now);
    }
}

#[test]
fn one_step_of_drift_is_allowed_and_no_more() {
    let step = 1_111_111_111 / 30;
    for (now, accepted) in [(step - 2, false), (step - 1, true), (step + 1, true), (step + 2, false)] {
        assert_eq!(rfc_secret().verify("050471", now * 30, None).is_some(), accepted, "step {}", now);
    }
}

#[test]
fn a_used_code_never_works_again() {
    let step = rfc_secret().verify("050 471", 1_111_111_111, None).unwrap();
    assert_eq!(rfc_secret().verify("050471", 1_111_111_111, Some(step)), None);
    assert_eq!(rfc_secret().verify("050471", 1_111_111_111, Some(step - 1)), Some(step));
}

#[test]
fn junk_is_refused() {
    for code in ["", "50471", "+50471", "0504711", "abcdef"] {
        assert_eq!(rfc_secret().verify(code, 1_111_111_111, None), None, "code {:?}", code);
    }
}

#[test]
fn setup_details_are_readable_by_an_app() {
    assert_eq!(rfc_secret().to_base32(), "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ");
    let url = rfc_secret().otpauth_url("Ofin Police", "a+b@example.com");
    assert!(url.starts_with("otpauth://totp/Ofin%20Police:a%2Bb%40example.com?secret=GEZDGNBV"), "{}", url);
    assert!(url.ends_with("&issuer=Ofin%20Police&algorithm=SHA1&digits=6&period=30"), "{}", url);
    assert_ne!(TotpSecret::generate().as_bytes(), TotpSecret::generate().as_bytes());
}

#[test]
fn recovery_codes_survive_how_people_type_them() {
    let codes = generate_recovery_codes(10);
    assert_eq!(codes.len(), 10);
    for code in &codes {
        assert_eq!(code.len(), 11);
        assert_eq!(&normalize_recovery_code(code), code);
        assert_eq!(&normalize_recovery_code(&format!(" {} ", code.to_lowercase().replace('-', " "))), code);
    }
    assert_eq!(normalize_recovery_code("oil23-abcde"), "01123-ABCDE");
}
