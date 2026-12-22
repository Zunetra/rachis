<h3 align="center">v0.2.0: files, tokens, webhooks, background jobs and a second factor</h3>

## Install

```toml
[dependencies]
rachis = { version = "0.2", features = ["full"] }
```

Add the `pg` feature for background jobs and idempotency keys. It is separate because it brings in a database driver.

## What is new

- **Files:** storage providers can read and delete as well as save. `LocalStorageProvider` (feature `local`) keeps files on disk for services that must work offline, with signed links that expire.
- **Upload limits:** `RouteLimits` gives one route a larger body limit and a longer timeout, while every other route keeps the defaults.
- **JWTs:** `JwtKeys` (feature `jwt`) signs tokens that carry your own claims. Every token has a type, so one kind can never pass as another, and secrets can be rotated without signing everyone out.
- **Webhooks:** `sign_webhook` and `verify_webhook` (feature `webhook`) cover sending and receiving, with a time limit on replays.
- **Startup and shutdown:** `serve` (feature `server`) finishes running requests on SIGTERM.
- **Message ids:** email and SMS sends return the provider's id, so delivery reports can be matched to messages.
- **Background jobs** (`rachis-pg`, a new crate): save a job in the same transaction as the change that needs it, then run it with retries. If a worker dies, another picks the job up. Delivery is at least once, so handlers must be safe to repeat.
- **Idempotency keys** (`rachis-pg`): a request sent twice applies once, even when both arrive together, and both get the same answer.
- **Pages:** cursor pages for list endpoints, with no count query.
- **Authenticator codes** (feature `totp`): setup links, code checks that refuse a reused code, and recovery codes.
- **Encryption for stored secrets** (feature `seal`): ChaCha20-Poly1305 with named keys, so a key can be rotated.

`rachis-pg` does not run migrations. Copy the SQL from its `sql` folder into your own.

## Upgrading from 0.1

| 0.1 | 0.2 |
| --- | --- |
| `HttpConfig { max_body_bytes, request_timeout, cors }` | `HttpConfig::new(max_body_bytes, request_timeout).cors(cors)` |
| `StorageError(message)` | `StorageError::Provider(message)`, `NotFound(key)` or `InvalidKey(key)` |
| Your own `StorageProvider` | Add `get` and `delete` |
| Your own `EmailProvider` or `NotificationProvider` | Return `SendReceipt::default()` instead of `()` |

Full list: [CHANGELOG.md](https://github.com/Zunetra/rachis/blob/main/CHANGELOG.md).
