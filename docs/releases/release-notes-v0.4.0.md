<h3 align="center">v0.4.0: the right answer for database errors</h3>

Until now, every `sqlx` error became a 500, even when the caller had simply sent a duplicate. With the `sqlx` feature, `?` now picks the right status by itself, and new helpers let a query say exactly what went wrong.

## Install

```toml
[dependencies]
# actix-web
rachis = { version = "0.4", features = ["actix", "full", "server", "sqlx"] }

# axum
rachis = { version = "0.4", features = ["axum", "full", "server", "sqlx"] }
```

Leave out `sqlx` if your app has no database. Rust 1.99 or later is required.

## Database errors

### What `?` does now

| Database error | Answer | Code |
| --- | --- | --- |
| Unique | 409 | `ALREADY_EXISTS` |
| Foreign key | 409 | `REFERENCE_CONFLICT` |
| Exclusion, such as overlapping bookings | 409 | `RECORD_CONFLICT` |
| Check | 422 | `INVALID_VALUE` |
| Deadlock, serialization failure, lock or pool timeout, too many connections, database starting | 503 with `Retry-After: 1` | `TRY_AGAIN` |
| Anything else, including a missing value, `RowNotFound` and a lost connection | 500 | None |

A duplicate now looks like this to the client:

```json
{ "message": "A record with these details already exists.", "success": false, "code": "ALREADY_EXISTS" }
```

This also covers deferred constraints, which only fail at `tx.commit().await?`.

### Say what went wrong

When a query has one failure you expect, name it:

```rust
use rachis::api::{ApiError, DbResultExt};
use sqlx::PgPool;

async fn add_supplier(pool: &PgPool, code: &str) -> Result<(), ApiError> {
    sqlx::query("INSERT INTO suppliers (code) VALUES ($1)")
        .bind(code)
        .execute(pool)
        .await
        .on_unique("That supplier code is taken.", "SUPPLIER_CODE_TAKEN")?;
    return Ok(());
}
```

| Helper | Answers with |
| --- | --- |
| `on_unique(message, code)` | 409 |
| `on_foreign_key(message, code)` | 409 |
| `on_check(message, code)` | 422 |

Any other failure still gets the default answer from the first table.

When a query can fail in several ways, or needs another status, `match` on `DbError`:

```rust
use rachis::api::{ApiError, DbError};

fn product_saved(result: Result<(), sqlx::Error>) -> Result<(), ApiError> {
    return result.map_err(|err| match DbError::of(&err) {
        DbError::Unique { constraint: Some("products_barcode_key") } => {
            ApiError::conflict_with_code("That barcode is taken.", "BARCODE_TAKEN")
        }
        DbError::ForeignKey { .. } => ApiError::bad_request_with_code("No such category.", "UNKNOWN_CATEGORY"),
        _ => ApiError::from(err),
    });
}
```

### Why these answers

- **A foreign key failure is a 409** because it has two meanings: the related record is missing, or this one is still in use. The default message covers both. Your query knows which, so use `on_foreign_key` to say so.
- **A lost connection is a 500, not a 503,** because the change may already have been saved. A 503 would invite a retry that applies it twice.
- **A missing required value is a 500** because your app should have caught it before the database did.
- **`RowNotFound` is a 500.** Use `fetch_optional` when a missing row is normal, and return your own 404.

### What clients and logs see

- The default messages never name a table, column or constraint.
- Default 409, 422 and 503 answers are logged as a warning with the status, database code, table and constraint. The rejected value is never in that log line.
- Failures you handle with a helper are not logged, because you expected them.

### Postgres 18

A delete blocked by `ON DELETE RESTRICT` has a new error code in Postgres 18: `23001` instead of `23503`. sqlx 0.8 does not count it as a foreign key error, so `is_foreign_key_violation()` misses it. `DbError` and `on_foreign_key` handle both codes, and CI tests both Postgres 17 and 18.

### MySQL and SQLite

Unique, foreign key and check failures work. Constraint names and exclusion constraints are Postgres only, and so are most of the transient errors.

## Also new

- **`ApiError::forbidden_with_data`:** a 403 that carries `data`, such as the plan limit that was reached. It matches `conflict_with_data`.
- **`ApiError::public_message`:** the message a client would see, for import reports and other places outside a response. Unlike `to_string()`, it hides the cause of a 500.
- **Five error codes** in `rachis::api::codes`: `ALREADY_EXISTS`, `REFERENCE_CONFLICT`, `RECORD_CONFLICT`, `INVALID_VALUE` and `TRY_AGAIN`.
- **`rachis-pg`:** a deadlock or timeout while saving a job or an idempotency key is now a 503, so the client knows to retry. Other database failures there stay a 500.
- **A terminal tour of the crates,** in the repository: `cargo run -p rachis --example tour`. No published crate depends on it.

## Upgrading from 0.3

1. **Change the version** to `0.4`, for every rachis crate you list.
2. **Use Rust 1.99 or later.** 0.3 needed 1.88.
3. **Add a `_` arm** anywhere you `match` on every `ApiError` variant. The enum is now `#[non_exhaustive]`, so later variants will not break your build.
4. **Check sign-up and invite routes.** A 409 there tells a stranger that an email has an account. Handle the duplicate yourself and give the same answer either way.
5. **Check alerts and tests that expect a 500.** Some are now a 409, 422 or 503. A bug that breaks a constraint now looks like a client error, so watch for the warning `Database error not handled by the query`.
6. **Retry the whole transaction** after a `TRY_AGAIN`, not only the query that failed.

| 0.3 | 0.4 |
| --- | --- |
| `.map_err(ApiError::internal)?` on a `sqlx` result | `?` |
| A `match` on `is_unique_violation()` | `.on_unique(message, code)?` |
| A `match` on `is_foreign_key_violation()` | `.on_foreign_key(message, code)?` |

Existing `match` code keeps working. The only one worth changing soon is `is_foreign_key_violation()` around deletes, before you move to Postgres 18.

There are no changes to `rachis-http`, `rachis-crypto`, `rachis-ratelimit` or `rachis-providers` beyond the version and the Rust requirement, and no new migrations for `rachis-pg`.

Full list: [CHANGELOG.md](https://github.com/Zunetra/rachis/blob/main/CHANGELOG.md).
