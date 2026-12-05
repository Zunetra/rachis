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

See the [repository README](https://github.com/Zunetra/rachis#readme) for the full picture. Licensed under [MIT](https://github.com/Zunetra/rachis/blob/main/LICENSE).
