# rachis-crypto

Hashing, constant-time comparison and opaque token helpers for Rust web backends.

- `hash_secret` and `verify_secret`: Argon2 on the blocking pool.
- `burn_verification_time`: equalises login timing when no account matches.
- `opaque_token`, `hash_token` and `token_prefix`: bearer tokens stored only as SHA-256.
- `secure_eq`, `numeric_code`, `random_hex`, `random_from_alphabet` and `generate_temp_password`.

Feature `api` (default) converts `CryptoError` into a 500 `ApiError`.

See the [repository README](https://github.com/Zunetra/rachis#readme) for the full picture. Licensed under [MIT](https://github.com/Zunetra/rachis/blob/main/LICENSE).
