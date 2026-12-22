//! Webhook signatures, sent and received.
#![cfg(feature = "webhook")]

use std::time::Duration;

use rachis_crypto::{WebhookError, sign_webhook, verify_hmac_sha256, verify_hmac_sha512, verify_webhook};

const SECRET: &str = "whsec_test";
const BODY: &[u8] = br#"{"event":"job.done"}"#;
const SENT_AT: u64 = 1_700_000_000;
const TOLERANCE: Duration = Duration::from_secs(300);

// Computed with Python's hmac module, so a change to the scheme cannot pass unnoticed.
#[test]
fn the_signature_matches_a_known_value() {
    assert_eq!(
        sign_webhook(SECRET, SENT_AT, BODY),
        "t=1700000000,v1=f86a58b1a8a35080339acb9adaaf07138b28ac2cb787c4437a5ff327c61d0ef1"
    );
}

#[test]
fn a_genuine_webhook_verifies_inside_the_window() {
    let header = sign_webhook(SECRET, SENT_AT, BODY);
    assert_eq!(verify_webhook(&[SECRET], &header, BODY, SENT_AT + 300, TOLERANCE), Ok(()));
    assert_eq!(verify_webhook(&[SECRET], &header, BODY, SENT_AT + 301, TOLERANCE), Err(WebhookError::Stale));
    assert_eq!(verify_webhook(&[SECRET], &header, BODY, SENT_AT - 301, TOLERANCE), Err(WebhookError::Stale));
}

#[test]
fn an_altered_body_timestamp_or_secret_is_refused() {
    let header = sign_webhook(SECRET, SENT_AT, BODY);
    let later = header.replace("t=1700000000", "t=1700000100");
    assert_eq!(verify_webhook(&[SECRET], &header, b"{}", SENT_AT, TOLERANCE), Err(WebhookError::Mismatch));
    assert_eq!(verify_webhook(&[SECRET], &later, BODY, SENT_AT, TOLERANCE), Err(WebhookError::Mismatch));
    assert_eq!(verify_webhook(&["other"], &header, BODY, SENT_AT, TOLERANCE), Err(WebhookError::Mismatch));
    assert_eq!(verify_webhook(&[], &header, BODY, SENT_AT, TOLERANCE), Err(WebhookError::Mismatch));
}

#[test]
fn either_secret_works_during_a_rotation() {
    let header = sign_webhook(SECRET, SENT_AT, BODY);
    assert_eq!(verify_webhook(&["whsec_new", SECRET], &header, BODY, SENT_AT, TOLERANCE), Ok(()));
}

#[test]
fn malformed_headers_are_refused() {
    for header in ["", "junk", "t=1700000000", "v1=00", "t=soon,v1=00"] {
        let result = verify_webhook(&[SECRET], header, BODY, SENT_AT, TOLERANCE);
        assert_eq!(result, Err(WebhookError::Malformed), "header {:?}", header);
    }
}

// RFC 4231, test case 2.
#[test]
fn plain_hmac_matches_the_published_values() {
    let message = b"what do ya want for nothing?";
    let sha256 = "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843";
    let sha512 = "164b7a7bfcf819e2e395fbe73b56e0a387bd64222e831fd610270cd7ea2505549758bf75c05a994a6d034f65f8f0e6fdcaeab1a34d4a6b4b636e070a38bce737";
    assert!(verify_hmac_sha256("Jefe", message, sha256));
    assert!(verify_hmac_sha512("Jefe", message, sha512));
    assert!(!verify_hmac_sha256("Jefe", b"something else", sha256));
    assert!(!verify_hmac_sha256("Jefe", message, "zz"));
    assert!(!verify_hmac_sha512("Jefe", message, "abc"));
}
