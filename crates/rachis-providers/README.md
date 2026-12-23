# rachis-providers

Email, SMS, payments and file storage behind traits, so your handlers never depend on one company. It works with any framework.

## Feature flags

Nothing is on by default. The traits and the `Log*` development versions are always there.

| Feature | What it adds | Trait |
| --- | --- | --- |
| `mailtrap` | `MailtrapProvider` | `EmailProvider` |
| `termii` | `TermiiProvider`, for Nigerian numbers | `NotificationProvider` |
| `paystack` | `PaystackProvider` | `PaymentProvider` |
| `r2` | `R2Provider`, for Cloudflare R2 | `StorageProvider` |
| `local` | `LocalStorageProvider`, for this machine's disk | `StorageProvider` |

```toml
rachis-providers = { version = "0.5", features = ["mailtrap", "r2"] }
```

## How it works

1. Your state holds the trait, such as `Arc<dyn EmailProvider>`.
2. At startup, pick the real provider, or the `Log*` one in development.
3. Handlers call the trait and never know which one they have.

```rust
use std::sync::Arc;

use rachis_providers::email::MailtrapProvider;
use rachis_providers::{EmailError, EmailProvider, LogEmailProvider};

fn choose_email(token: Option<String>, production: bool) -> Result<Arc<dyn EmailProvider>, String> {
    return match token {
        Some(token) => {
            let from = "no-reply@example.com".to_string();
            Ok(Arc::new(MailtrapProvider::new(token, from, "My App".to_string(), None)))
        }
        None if production => Err("an email token is required in production".to_string()),
        None => Ok(Arc::new(LogEmailProvider)),
    };
}

async fn send_welcome(email: &dyn EmailProvider, to: &str) -> Result<Option<String>, EmailError> {
    let receipt = email.send(to, "Welcome", "Your account is ready.").await?;
    return Ok(receipt.provider_id); // matches the provider's delivery reports
}
```

**Never use `Log*` providers in production, and refuse to start with them, as above.** `LogEmailProvider` and `LogNotificationProvider` write whole messages to the logs, including reset codes. `LogPaymentProvider` accepts every webhook signature.

## When a call fails

`EmailError`, `NotificationError` and `PaymentError` are all the same type, `ProviderError`. Each kind says what to do next:

| Error | Meaning | What to do |
| --- | --- | --- |
| `Rejected` | The request was refused, such as a wrong address | Stop. It will never work |
| `Temporary` | The provider was busy or unreachable, and did nothing | Try again, after `retry_after` when it is set |
| `Credentials` | Your account was refused: a wrong key, or an unpaid balance | Stop, and alert someone |
| `Unknown` | It timed out or broke halfway, so it may have worked | A repeated message is usually fine. **Never repeat a payment without checking first** |

```rust
use std::time::Duration;

use rachis_providers::ProviderError;

fn wait_before_retry(err: &ProviderError) -> Option<Duration> {
    return match err {
        ProviderError::Temporary { retry_after, .. } => Some(retry_after.unwrap_or(Duration::from_secs(10))),
        _ => None,
    };
}
```

The text inside is for your logs. It can repeat what the provider said, so do not show it to customers.

Mailtrap, Termii and Paystack calls give up after 30 seconds, or after 5 when the provider cannot be reached.

## Email with Mailtrap

The last argument of `MailtrapProvider::new` is an inbox id. **With one, mail is captured and never delivered. Without one, it reaches real people.**

## SMS with Termii

```rust
use rachis_providers::sms::TermiiProvider;
use rachis_providers::{NotificationError, NotificationProvider};

async fn send_code(api_key: String, phone: &str) -> Result<(), NotificationError> {
    let sms = TermiiProvider::new(api_key, "MyApp".to_string(), "dnd".to_string());
    sms.send_sms(phone, "Your code is 042917.").await?;
    return Ok(());
}
```

Local numbers such as `08012345678` are converted for you. Use the `dnd` channel: `generic` silently skips numbers on Nigeria's do-not-disturb list.

## Payments with Paystack

```rust
use rachis_providers::{PaymentError, PaymentProvider};

async fn start_checkout(payments: &dyn PaymentProvider, email: &str) -> Result<String, PaymentError> {
    let checkout = payments.initiate("order-1", 500_000, "NGN", email).await?; // kobo, so 5,000 naira
    return Ok(checkout.authorization_url); // send the payer here
}

fn is_genuine(payments: &dyn PaymentProvider, raw_body: &[u8], signature: &str) -> bool {
    return payments.verify_webhook_signature(raw_body, signature); // the x-paystack-signature header
}
```

Verify the raw body before parsing it. There are no refunds, transfers or subaccounts.

## Files

```rust
use rachis_providers::{ContentDisposition, StorageError, StorageProvider};

async fn save_and_link(files: &dyn StorageProvider, scan: Vec<u8>) -> Result<String, StorageError> {
    let key = "cases/42/scan.jpg";
    files.put(key, scan, "image/jpeg").await?;
    return files.presigned_url(key, ContentDisposition::Inline, "scan.jpg").await; // lasts five minutes
}

async fn read_if_present(files: &dyn StorageProvider, key: &str) -> Result<Option<Vec<u8>>, StorageError> {
    return match files.get(key).await {
        Ok(bytes) => Ok(Some(bytes)),
        Err(StorageError::NotFound(_)) => Ok(None),
        Err(err) => Err(err),
    };
}
```

- **Keys** are relative paths. Every provider refuses the same unsafe ones: empty, absolute, containing `..`, or using a backslash, colon or control character.
- **Deleting a missing file succeeds,** so a cleanup can safely run again.
- **Files are held in memory** while they are saved or read.

### Public files

For files anyone may see, such as product photos. They keep one address for good, and browsers may cache them for a year.

```rust
use rachis_providers::{StorageError, StorageProvider};

async fn save_product_photo(files: &dyn StorageProvider, photo: Vec<u8>) -> Result<String, StorageError> {
    let key = "products/7/019b2f.jpg";
    files.put_public(key, photo, "image/jpeg").await?;
    return files.public_url(key); // no expiry, no signature
}
```

- **They are off until you set them up,** and return `StorageError::PublicFilesOff`.
- **They are kept apart from private files.** `get`, `delete` and `presigned_url` never see them. Remove one with `delete_public`.
- **Use a new key when a file changes.** A copy that is already cached is not refreshed, and a deleted one can stay cached.

| Provider | Turn it on with | You also need |
| --- | --- | --- |
| `R2Provider` | `with_public_bucket(bucket, base_url)` | A second bucket with your own domain connected. R2 makes whole buckets public, so never use the private one |
| `LocalStorageProvider` | `with_public_folder(folder, base_url)` | A route that serves `get_public(key)`, with `PUBLIC_CACHE_CONTROL` as its `Cache-Control` header |

### Files on local disk

For apps that must work offline. A file is written fully before it appears under its key, so a power cut never leaves half of one.

Links point at a route in your own app. **That route must call `verify_link` first.**

```rust
use rachis_providers::{LinkQuery, LocalStorageProvider, StorageError, StorageProvider};

fn open_storage(link_secret: String) -> Result<LocalStorageProvider, StorageError> {
    // The secret must be at least 32 bytes.
    return LocalStorageProvider::new("/var/lib/my-app/files", "https://api.example.com/files", link_secret);
}

// Call this from GET /files/{key}, with the decoded path and the query string.
async fn serve_file(files: &LocalStorageProvider, key: &str, link: &LinkQuery) -> Option<(String, Vec<u8>)> {
    let disposition = files.verify_link(key, link).ok()?;
    let bytes = files.get(key).await.ok()?;
    return Some((disposition.header_value(&link.filename), bytes)); // the Content-Disposition header
}
```

`LinkQuery` works with either framework's query extractor. The content type is not kept, so store it with your own record.

## Your own provider

```rust
use rachis_providers::{EmailError, EmailProvider, SendReceipt};

struct MyMailServer;

#[async_trait::async_trait]
impl EmailProvider for MyMailServer {
    async fn send(&self, to: &str, _subject: &str, _body: &str) -> Result<SendReceipt, EmailError> {
        if !to.contains('@') {
            return Err(EmailError::Rejected("that is not an address".to_string()));
        }
        return Ok(SendReceipt { provider_id: Some("message-1".to_string()) });
    }
}
```

Part of [rachis](https://github.com/Zunetra/rachis#readme). Licensed under [MIT](https://github.com/Zunetra/rachis/blob/main/LICENSE).
