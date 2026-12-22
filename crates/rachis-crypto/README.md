# rachis-crypto

Passwords, tokens, JWTs, webhook signatures, authenticator codes and encryption for Rust web backends. It works with any framework.

## Feature flags

Nothing is on by default. Password hashing and random tokens are always there.

| Feature | What it adds |
| --- | --- |
| `api` | Turns this crate's errors into `rachis_api::ApiError`, so `?` works in handlers |
| `jwt` | `JwtKeys` |
| `webhook` | `sign_webhook`, `verify_webhook` and plain HMAC checks |
| `totp` | `TotpSecret` and recovery codes |
| `seal` | `SealKeys` |

```toml
rachis-crypto = { version = "0.4", features = ["api", "jwt"] }
```

## Passwords

Argon2 is slow on purpose, so it runs on tokio's blocking pool.

```rust,no_run
use rachis_crypto::{CryptoError, burn_verification_time, hash_secret, verify_secret};

async fn save_password(password: &str) -> Result<String, CryptoError> {
    return hash_secret(password).await;
}

async fn password_matches(stored_hash: Option<&str>, password: &str) -> Result<bool, CryptoError> {
    let Some(hash) = stored_hash else {
        // No such account: take as long as a wrong password would, so timing reveals nothing.
        burn_verification_time(password).await;
        return Ok(false);
    };
    return verify_secret(password, hash).await;
}
```

## Random tokens

For refresh tokens, invites and API keys. Store only the hash.

```rust
use rachis_crypto::{hash_token, opaque_token, token_prefix};

let token = opaque_token(); // send this once
let stored = hash_token(&token); // save this
let shown = token_prefix(&token, 8); // safe to show again in a list

assert_eq!(token.len(), 64);
assert_ne!(token, stored);
assert_eq!(shown.len(), 8);
```

Codes people type:

| Function | Makes |
| --- | --- |
| `numeric_code(6)` | A one-time code such as `042917` |
| `random_from_alphabet(UNAMBIGUOUS_UPPER, 8)` | A code to read aloud, with no I, O, 0 or 1 |
| `generate_temp_password()` | A 16-character password with a capital, a digit and a symbol |

## JWTs

Bring your own claims. rachis sets and checks `iat`, `exp`, `iss`, `aud` and `typ`, so your claims cannot use those names.

```rust
use std::time::Duration;

use rachis_crypto::JwtKeys;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct SessionClaims {
    sub: String,
    school_id: u32,
}

let keys = JwtKeys::new("read-this-from-the-environment-instead", "my-app", "my-app-api").unwrap();
let claims = SessionClaims { sub: "user-1".into(), school_id: 7 };
let token = keys.sign("access", &claims, Duration::from_secs(900)).unwrap();

let session = keys.verify::<SessionClaims>("access", &token).unwrap();
assert_eq!(session.claims.school_id, 7);

// The type is always checked, so one kind of token never passes as another.
assert!(keys.verify::<SessionClaims>("password-reset", &token).is_err());
```

- **Changing the secret:** build with the new one and add `.with_previous_secret(old)`. Old tokens still verify, and new ones use the new secret. Remove the old one once its last token has expired.
- **Offline sessions:** `verify_ignoring_expiry` checks everything except age. Set your own limit with `expires_at`.
- With `api`, an expired or invalid token becomes a 401 `INVALID_TOKEN`.

## Webhooks

```rust
use std::time::Duration;

use rachis_crypto::{WebhookError, sign_webhook, verify_webhook};

let secret = "whsec_example";
let body = br#"{"event":"scan.read"}"#;
let now = 1_700_000_000; // unix seconds
let five_minutes = Duration::from_secs(300);

let header = sign_webhook(secret, now, body); // t=1700000000,v1=...

assert_eq!(verify_webhook(&[secret], &header, body, now, five_minutes), Ok(()));
assert_eq!(verify_webhook(&[secret], &header, b"{}", now, five_minutes), Err(WebhookError::Mismatch));
assert_eq!(verify_webhook(&[secret], &header, body, now + 600, five_minutes), Err(WebhookError::Stale));
```

- **Verify the raw body** before parsing it. Parsing and writing it again changes the bytes.
- **Ignore repeats.** The same webhook can arrive twice inside the window, so remember the event ids you have handled.
- Pass two secrets while you change one.
- `verify_hmac_sha256` and `verify_hmac_sha512` check providers that sign only the body, such as Mailtrap and Paystack.

## Authenticator codes

```rust
use rachis_crypto::TotpSecret;

let secret = TotpSecret::generate();
let link = secret.otpauth_url("My App", "ada@example.com"); // show it as a QR code
assert!(link.starts_with("otpauth://totp/My%20App:ada%40example.com?secret="));

// The published test secret and code from RFC 6238.
let secret = TotpSecret::from_bytes(b"12345678901234567890".to_vec());
let step = secret.verify("287082", 59, None).unwrap();

// Save the step. Passing it back means the same code never works twice.
assert_eq!(secret.verify("287082", 59, Some(step)), None);
```

- **Save the step with a condition,** such as `WHERE last_used_step < $1`, so two requests at once cannot both succeed.
- **Limit attempts.** Six digits can be guessed.
- **Encrypt the secret** before storing it. `SealKeys` below does that.
- For a lost phone, show `generate_recovery_codes(10)` once, and store `hash_token` of each. Run what people type through `normalize_recovery_code` first.

## Encrypting stored secrets

For values you must read back. Passwords should be hashed instead.

```rust
use rachis_crypto::{KeySource, SealKeys};

let source = KeySource {
    secret: "read-this-from-the-environment-instead",
    salt: "my-app-mfa-v1",
    info: "totp-secret",
};
let keys = SealKeys::new("k1", source).unwrap();

// The context ties the value to its owner, so it cannot be copied to another person's row.
let sealed = keys.seal(b"the secret", b"user-1").unwrap();
assert_eq!(keys.open(&sealed, b"user-1").unwrap(), b"the secret");
assert!(keys.open(&sealed, b"user-2").is_err());
```

To change keys, build with a new id and add the old one using `.with_previous(..)`. `is_outdated` tells you which values to seal again. Never change the salt or info for values you have already stored.

Part of [rachis](https://github.com/Zunetra/rachis#readme). Licensed under [MIT](https://github.com/Zunetra/rachis/blob/main/LICENSE).
