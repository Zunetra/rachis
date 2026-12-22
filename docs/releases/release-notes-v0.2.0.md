<h3 align="center">v0.2.0: files, tokens, webhooks and clean shutdown</h3>

## Install

```toml
[dependencies]
rachis = { version = "0.2", features = ["full"] }
```

## What is new

- **Files:** storage providers can read and delete as well as save. `LocalStorageProvider` (feature `local`) keeps files on disk for services that must work offline, with signed links that expire.
- **Upload limits:** `RouteLimits` gives one route a larger body limit and a longer timeout, while every other route keeps the defaults.
- **JWTs:** `JwtKeys` (feature `jwt`) signs tokens that carry your own claims. Every token has a type, so one kind can never pass as another, and secrets can be rotated without signing everyone out.
- **Webhooks:** `sign_webhook` and `verify_webhook` (feature `webhook`) cover sending and receiving, with a time limit on replays.
- **Startup and shutdown:** `serve` (feature `server`) finishes running requests on SIGTERM.
- **Message ids:** email and SMS sends return the provider's id, so delivery reports can be matched to messages.

## Upgrading from 0.1

| 0.1 | 0.2 |
| --- | --- |
| `HttpConfig { max_body_bytes, request_timeout, cors }` | `HttpConfig::new(max_body_bytes, request_timeout).cors(cors)` |
| `StorageError(message)` | `StorageError::Provider(message)`, `NotFound(key)` or `InvalidKey(key)` |
| Your own `StorageProvider` | Add `get` and `delete` |
| Your own `EmailProvider` or `NotificationProvider` | Return `SendReceipt::default()` instead of `()` |

Full list: [CHANGELOG.md](https://github.com/Zunetra/rachis/blob/main/CHANGELOG.md).
