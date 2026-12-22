# rachis-providers

Email, SMS, payment and storage provider traits for Rust web backends.

- Traits: `EmailProvider`, `NotificationProvider`, `PaymentProvider`, `StorageProvider`.
- `Log*` implementations of each for development. Never use them in production.

| Feature | Provider |
| --- | --- |
| `mailtrap` | `MailtrapProvider` |
| `termii` | `TermiiProvider` |
| `paystack` | `PaystackProvider` |
| `r2` | `R2Provider` |
| `local` | `LocalStorageProvider` |

## Storage

`StorageProvider` saves, reads, deletes and links to files. Keys are relative paths, and every provider refuses unsafe ones.

`LocalStorageProvider` works offline. Its links point at a route in your app, which must call `verify_link` before serving the file.

## Current limits

- Files are held in memory while they are saved or read.
- `LocalStorageProvider` does not keep a file's content type.
- `PaymentProvider` starts a checkout and verifies webhooks. It has no refunds, transfers or subaccounts.
- `LogEmailProvider` logs whole messages, including reset codes, and `LogPaymentProvider` accepts every webhook signature.

See the [repository README](https://github.com/Zunetra/rachis#readme) for the full picture. Licensed under [MIT](https://github.com/Zunetra/rachis/blob/main/LICENSE).
