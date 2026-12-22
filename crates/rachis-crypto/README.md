# rachis-crypto

Hashing, constant-time comparison and opaque token helpers for Rust web backends.

- `hash_secret` and `verify_secret`: Argon2 on the blocking pool.
- `burn_verification_time`: equalises login timing when no account matches.
- `opaque_token`, `hash_token` and `token_prefix`: bearer tokens stored only as SHA-256.
- `secure_eq`, `numeric_code`, `random_hex`, `random_from_alphabet` and `generate_temp_password`.
- Feature `jwt`: `JwtKeys` signs and verifies tokens carrying your own claims, with a required token type and secret rotation.
- Feature `totp`: `TotpSecret` makes setup links and checks authenticator codes, refusing one that was already used. `generate_recovery_codes` and `normalize_recovery_code` cover a lost phone.
- Feature `seal`: `SealKeys` encrypts secrets the app must read back, with key rotation.
- Feature `webhook`: `sign_webhook`, `verify_webhook`, `verify_hmac_sha256` and `verify_hmac_sha512`.

Feature `api` (default) converts `CryptoError` into a 500 `ApiError`.

See the [repository README](https://github.com/Zunetra/rachis#readme) for the full picture. Licensed under [MIT](https://github.com/Zunetra/rachis/blob/main/LICENSE).
