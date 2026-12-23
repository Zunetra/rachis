# rachis-api

One error shape, one success shape, redirects and cursor pages for Rust web backends. Return them straight from actix-web or axum handlers.

## Feature flags

Nothing is on by default.

| Feature | What it adds |
| --- | --- |
| `actix` | `ResponseError` for `ApiError`, and `Responder` for the success and redirect types |
| `axum` | `IntoResponse` for all of them, plus `ApiError::status` and `ApiError::from_status` |
| `sqlx` | Gives each database error the right status, so `?` works on them. Adds `DbError` and `DbResultExt` |
| `argon2`, `jwt` | Turns that library's errors into a 500, so `?` works on them |
| `openapi` | `utoipa::ToSchema` on the response and page types |

```toml
# actix-web
rachis-api = { version = "0.5", features = ["actix"] }

# axum
rachis-api = { version = "0.5", features = ["axum"] }

# The core alone
rachis-api = "0.5"
```

## What clients see

```json
{ "message": "Student found.", "data": { "id": 1 }, "success": true }
```

```json
{ "message": "No such student.", "success": false, "code": "STUDENT_NOT_FOUND" }
```

- `code` is the stable part. Clients branch on it, never on `message`.
- `data` and `fields` appear only on errors that carry them.
- A 500 always says `Something went wrong.` The real cause goes to the logs.

## actix-web

```rust,no_run
use actix_web::{App, HttpServer, web};
use rachis_api::{ApiEnvelope, ApiError, ApiResponse};
use serde::{Deserialize, Serialize};

#[derive(Serialize)]
struct Student {
    id: u32,
    name: String,
}

#[derive(Deserialize)]
struct NewStudent {
    name: String,
}

async fn show_student(id: web::Path<u32>) -> Result<ApiEnvelope<Student>, ApiError> {
    if *id != 1 {
        return Err(ApiError::not_found_with_code("No such student.", "STUDENT_NOT_FOUND"));
    }
    return Ok(ApiEnvelope::ok("Student found.", Student { id: 1, name: "Ada".into() }));
}

async fn create_student(body: web::Json<NewStudent>) -> Result<ApiResponse<Student>, ApiError> {
    if body.name.trim().is_empty() {
        return Err(ApiError::validation("Check the form.", [("name", "Enter a name.")]));
    }
    let student = Student { id: 2, name: body.into_inner().name };
    return Ok(ApiResponse::created("Student created.", student).location("/students/2"));
}

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    return HttpServer::new(|| {
        App::new()
            .service(web::resource("/students").route(web::post().to(create_student)))
            .service(web::resource("/students/{id}").route(web::get().to(show_student)))
    })
    .bind(("127.0.0.1", 3000))?
    .run()
    .await;
}
```

## axum

```rust
use axum::extract::Path;
use axum::routing::get;
use axum::{Json, Router};
use rachis_api::{ApiEnvelope, ApiError, ApiResponse};

async fn show_student(Path(id): Path<u32>) -> Result<ApiEnvelope<String>, ApiError> {
    if id != 1 {
        return Err(ApiError::not_found_with_code("No such student.", "STUDENT_NOT_FOUND"));
    }
    return Ok(ApiEnvelope::ok("Student found.", "Ada".to_string()));
}

async fn create_student(Json(name): Json<String>) -> ApiResponse<String> {
    return ApiResponse::created("Student created.", name).location("/students/2");
}

fn routes() -> Router {
    return Router::new().route("/students/{id}", get(show_student).post(create_student));
}
```

## Choosing an error

| Situation | Use |
| --- | --- |
| Any status, with a message | `ApiError::not_found("...")`, `ApiError::conflict("...")` and so on, one for each 4xx and 5xx |
| The client must react to it | The `_with_code` form, such as `ApiError::forbidden_with_code("...", "INSUFFICIENT_ROLE")` |
| Any failed login | `ApiError::invalid_credentials()`, whichever field was wrong |
| Invalid form fields | `ApiError::validation("...", [("email", "...")])` |
| Over a rate limit | `ApiError::too_many_requests(Some(seconds))`, which sets `Retry-After` |
| The client needs detail to act on | `ApiError::conflict_with_data(...)` or `ApiError::forbidden_with_data(...)` |
| A database error | `?`, or a helper from [Database errors](#database-errors) |
| A failure that is not the caller's fault | `.map_err(ApiError::internal)` |

To show an error outside a response, such as in an import report, use `public_message()`. It hides the cause of a 500, which `to_string()` does not.

## Database errors

With the `sqlx` feature, `?` on a `sqlx` result gives each error the right status:

| Database error | Answer | Code |
| --- | --- | --- |
| Unique | 409 | `ALREADY_EXISTS` |
| Foreign key | 409 | `REFERENCE_CONFLICT` |
| Exclusion, such as overlapping bookings | 409 | `RECORD_CONFLICT` |
| Check | 422 | `INVALID_VALUE` |
| Deadlock, serialization failure, lock or pool timeout, too many connections, database starting | 503 with `Retry-After` | `TRY_AGAIN` |
| Anything else, including a missing value, `RowNotFound` and a lost connection | 500 | None |

These messages are general, and never name a table or constraint. When you expect a failure, say what went wrong:

```rust
use rachis_api::{ApiError, DbError, DbResultExt};

// One expected failure.
fn supplier_saved(result: Result<(), sqlx::Error>) -> Result<(), ApiError> {
    return result.on_unique("That supplier code is taken.", "SUPPLIER_CODE_TAKEN");
}

// Several. Constraint names come from your migration.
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

- **A foreign key error has two meanings:** the related record is missing, or this one is still in use. Your query knows which, so say so.
- **Handle duplicates yourself where they reveal something.** On sign-up, a 409 tells a stranger that an email has an account.
- **After a `TRY_AGAIN`,** run the whole transaction again, not only the query that failed.
- **A lost connection is a 500** because the change may already have been saved.
- **Logs:** default 4xx and 503 answers log the table, constraint and database code as a warning.
- **MySQL and SQLite:** unique, foreign key and check failures work. Constraint names and exclusion constraints are Postgres only, and so are most of the transient errors.

## Choosing a success

| Answer | Use |
| --- | --- |
| 200 | `ApiEnvelope::ok(message, data)` |
| 201 with `Location` | `ApiResponse::created(message, data).location(uri)` |
| 202 | `ApiResponse::accepted(message, data)` |
| 204, no body | `ApiResponse::no_content()` |
| After a form post | `ApiRedirect::see_other(uri)` |

## Pages

Fetch one row more than the page holds. The extra row shows whether another page exists, so no count query is needed.

```rust
use rachis_api::{ApiError, Page, PageQuery};

fn list_numbers(query: &PageQuery) -> Result<Page<u32>, ApiError> {
    let request = query.resolve::<u32>(20, 100)?; // default limit, largest limit
    let after = request.after.unwrap_or(0);

    // Stands in for: WHERE id > $1 ORDER BY id LIMIT $2
    let rows: Vec<u32> = (after + 1..=50).take(request.fetch_limit() as usize).collect();
    return Page::from_rows(rows, request.limit, |id| *id);
}

let first = list_numbers(&PageQuery { limit: Some(2), cursor: None }).unwrap();
assert_eq!(first.items, [1, 2]);

let second = list_numbers(&PageQuery { limit: Some(2), cursor: first.next_cursor }).unwrap();
assert_eq!(second.items, [3, 4]);
```

The cursor must be unique per row, or rows that share a value are skipped. When sorting by date, use the date and the id together.

## Another framework

Each type has a `render` method that returns plain parts: a status, headers and a body. An adapter only has to send them.

```rust
use rachis_api::ApiError;

let rendered = ApiError::too_many_requests(Some(60)).render();
assert_eq!(rendered.status, 429);
assert_eq!(rendered.retry_after_secs, Some(60));
```

Part of [rachis](https://github.com/Zunetra/rachis#readme). Licensed under [MIT](https://github.com/Zunetra/rachis/blob/main/LICENSE).
