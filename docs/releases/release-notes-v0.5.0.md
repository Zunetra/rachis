<h3 align="center">v0.5.0: repeating jobs, public files and clearer failures</h3>

Jobs can repeat and tell you when they give up. Files can have a lasting public address. Provider errors now say whether to try again.

## Install

```toml
[dependencies]
# actix-web
rachis = { version = "0.5", features = ["actix", "full", "server", "sqlx"] }

# axum
rachis = { version = "0.5", features = ["axum", "full", "server", "sqlx"] }
```

Add `pg` for jobs and schedules. Rust 1.99 or later is required, as before.

## Errors that say what to do

Email, SMS and payment errors were only text. They are now one type, `ProviderError`:

| Error | Meaning | What to do |
| --- | --- | --- |
| `Rejected` | The request was refused, such as a wrong address | Stop |
| `Temporary` | The provider was busy or unreachable, and did nothing | Try again, after `retry_after` when it is set |
| `Credentials` | Your account was refused | Stop, and alert someone |
| `Unknown` | It timed out or broke halfway, so it may have worked | Check before repeating a payment |

In a job, `JobError::retry_after` waits as long as the provider asked.

## Jobs that repeat

```rust
use rachis::pg::{InvalidTime, Schedule, Worker};

fn add_summary(worker: Worker) -> Result<Worker, InvalidTime> {
    return Ok(worker.schedule("evening_summary", Schedule::daily(20, 0, "Africa/Lagos")?));
}
```

- `daily`, `weekly` and `every` are available. Local times follow clock changes.
- Each run happens once, however many servers you have.
- Runs missed while no worker was up become a single late one.

## A signal when a job gives up

`Worker::on_dead` calls your code in the same transaction that marks the job `dead`, so an alert is never lost between the two. It also covers a worker that crashed on the last attempt.

## Public files

`put_public` saves a file anyone may see, and `public_url` gives its lasting address. Turn it on with `R2Provider::with_public_bucket` or `LocalStorageProvider::with_public_folder`. Public and private files are always kept apart.

## Fixed

- **Mailtrap, Termii and Paystack calls could wait forever.** They now give up after 30 seconds, or after 5 when the provider cannot be reached.
- **`Retry-After` was always the full window.** A blocked caller is now told the time that is left.

## Upgrading from 0.4

1. **Change the version** to `0.5`, for every rachis crate you list.
2. **Your own email, SMS or payment provider:** replace `EmailError(text)` with the kind that fits, such as `EmailError::Rejected(text)`.
3. **Your own rate limiter:** return `Hit { count, resets_in }` from `hit`.
4. **A `match` on `StorageError`** needs a `_` arm.
5. **To use schedules,** copy [`schedules.sql`](https://github.com/Zunetra/rachis/blob/main/crates/rachis-pg/sql/schedules.sql) into a migration. Nothing else needs one.

If you only call the providers and `enforce`, only the version changes.

Full list: [CHANGELOG.md](https://github.com/Zunetra/rachis/blob/main/CHANGELOG.md).
