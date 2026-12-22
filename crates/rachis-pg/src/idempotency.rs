use rachis_api::{ApiError, DbError, codes};
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use sqlx::{PgConnection, Row};

/// The table idempotency keys need. Copy it into your own migration.
pub const IDEMPOTENCY_SQL: &str = include_str!("../sql/idempotency.sql");

/// How long a stored answer is replayed. After that the key can be used again.
pub const IDEMPOTENCY_HOURS: i32 = 24;

const MAX_KEY_CHARS: usize = 200;
#[cfg(any(feature = "actix", feature = "axum"))]
const IDEMPOTENCY_HEADER: &str = "idempotency-key";

// === IdempotencyKey

/// The caller's `Idempotency-Key` header: up to 200 visible ASCII characters, unique per change.
///
/// With the `axum` or `actix` feature it is an extractor, and a missing key is a 400.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdempotencyKey(String);

impl IdempotencyKey {
    /// Checks the raw header value.
    pub fn from_header(value: Option<&str>) -> Result<Self, IdempotencyError> {
        let key = value.map(str::trim).unwrap_or_default();
        if key.is_empty() || key.len() > MAX_KEY_CHARS || !key.chars().all(|c| c.is_ascii_graphic()) {
            return Err(IdempotencyError::BadKey);
        }
        return Ok(IdempotencyKey(key.to_string()));
    }

    /// The key as sent.
    pub fn as_str(&self) -> &str {
        return &self.0;
    }
}

#[cfg(feature = "axum")]
impl<S: Send + Sync> axum::extract::FromRequestParts<S> for IdempotencyKey {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut axum::http::request::Parts, _state: &S) -> Result<Self, Self::Rejection> {
        let value = parts.headers.get(IDEMPOTENCY_HEADER).and_then(|value| value.to_str().ok());
        return Ok(IdempotencyKey::from_header(value)?);
    }
}

#[cfg(feature = "actix")]
impl actix_web::FromRequest for IdempotencyKey {
    type Error = ApiError;
    type Future = std::future::Ready<Result<Self, ApiError>>;

    fn from_request(request: &actix_web::HttpRequest, _payload: &mut actix_web::dev::Payload) -> Self::Future {
        let value = request.headers().get(IDEMPOTENCY_HEADER).and_then(|value| value.to_str().ok());
        return std::future::ready(IdempotencyKey::from_header(value).map_err(ApiError::from));
    }
}

// === Errors

/// Why a request could not go ahead under its key.
#[derive(Debug, thiserror::Error)]
pub enum IdempotencyError {
    /// The header is missing, too long or not visible ASCII.
    #[error("the idempotency key is missing or not usable")]
    BadKey,
    /// The key was already used for a different request.
    #[error("the idempotency key was used for a different request")]
    Conflict,
    /// The key was saved without an answer, because [`finish_idempotent`] was never called.
    #[error("the first request with this key has no stored answer")]
    Unfinished,
    /// The answer does not serialize to JSON.
    #[error("the answer could not be encoded: {0}")]
    Response(#[from] serde_json::Error),
    /// The database failed.
    #[error("idempotency storage failed: {0}")]
    Database(#[from] sqlx::Error),
}

// A constraint failure on the idempotency table is not the caller's fault, so it stays a 500.
impl From<IdempotencyError> for ApiError {
    fn from(err: IdempotencyError) -> Self {
        return match err {
            IdempotencyError::BadKey => ApiError::bad_request_with_code(
                "Send an Idempotency-Key header of up to 200 characters, unique per change.",
                codes::IDEMPOTENCY_KEY_REQUIRED,
            ),
            IdempotencyError::Conflict => ApiError::conflict_with_code(
                "That Idempotency-Key was already used for a different request.",
                codes::IDEMPOTENCY_CONFLICT,
            ),
            IdempotencyError::Database(source) if DbError::of(&source) == DbError::Transient => ApiError::from(source),
            other => ApiError::internal(other),
        };
    }
}

// === Storage

/// What to do with a request, from [`begin_idempotent`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Idempotency {
    /// The first time this key is seen. Do the work, then call [`finish_idempotent`].
    Fresh,
    /// Already done. Send this answer again and change nothing.
    Replay {
        /// The first answer's HTTP status.
        status: u16,
        /// The first answer's JSON body.
        response: Value,
    },
}

/// Reserves `key` before the work starts, or returns the stored answer.
///
/// `conn` must be the transaction that makes the change, at the default isolation level. A second
/// request with the same key waits here until the first commits, then gets its answer. If the first
/// rolls back, the key is free again and the second goes ahead.
///
/// `scope` keeps callers apart, such as an API key id with the route. `request` is the raw body,
/// used to notice a key reused for something else.
pub async fn begin_idempotent(
    conn: &mut PgConnection,
    scope: &str,
    key: &IdempotencyKey,
    request: &[u8],
) -> Result<Idempotency, IdempotencyError> {
    let request_hash: String = Sha256::digest(request).iter().map(|byte| format!("{:02x}", byte)).collect();

    // An expired key is taken over in place, under the same row lock that makes a second request wait.
    let reserved = sqlx::query(
        "INSERT INTO rachis_idempotency (scope, key, request_hash) VALUES ($1, $2, $3)
         ON CONFLICT (scope, key) DO UPDATE
             SET request_hash = EXCLUDED.request_hash, status_code = NULL, response = NULL, created_at = now()
             WHERE rachis_idempotency.created_at < now() - make_interval(hours => $4)",
    )
    .bind(scope)
    .bind(key.as_str())
    .bind(&request_hash)
    .bind(IDEMPOTENCY_HOURS)
    .execute(&mut *conn)
    .await?;
    if reserved.rows_affected() == 1 {
        return Ok(Idempotency::Fresh);
    }

    let row =
        sqlx::query("SELECT request_hash, status_code, response FROM rachis_idempotency WHERE scope = $1 AND key = $2")
            .bind(scope)
            .bind(key.as_str())
            .fetch_one(&mut *conn)
            .await?;
    if row.try_get::<String, _>("request_hash")? != request_hash {
        return Err(IdempotencyError::Conflict);
    }
    let status: Option<i32> = row.try_get("status_code")?;
    let response: Option<Value> = row.try_get("response")?;
    return match (status.and_then(|status| u16::try_from(status).ok()), response) {
        (Some(status), Some(response)) => Ok(Idempotency::Replay { status, response }),
        _ => Err(IdempotencyError::Unfinished),
    };
}

/// Stores the answer in the same transaction as the change, just before it commits.
///
/// Return an error instead of calling this when the request fails: the rollback frees the key.
pub async fn finish_idempotent<T: Serialize>(
    conn: &mut PgConnection,
    scope: &str,
    key: &IdempotencyKey,
    status: u16,
    response: &T,
) -> Result<(), IdempotencyError> {
    let result =
        sqlx::query("UPDATE rachis_idempotency SET status_code = $3, response = $4 WHERE scope = $1 AND key = $2")
            .bind(scope)
            .bind(key.as_str())
            .bind(i32::from(status))
            .bind(serde_json::to_value(response)?)
            .execute(&mut *conn)
            .await?;
    if result.rows_affected() == 0 {
        return Err(IdempotencyError::Database(sqlx::Error::RowNotFound));
    }
    return Ok(());
}

/// Deletes keys too old to be replayed, and returns how many. Run it daily.
pub async fn purge_idempotency_keys(conn: &mut PgConnection) -> Result<u64, sqlx::Error> {
    let result = sqlx::query("DELETE FROM rachis_idempotency WHERE created_at < now() - make_interval(hours => $1)")
        .bind(IDEMPOTENCY_HOURS)
        .execute(&mut *conn)
        .await?;
    return Ok(result.rows_affected());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_usable_keys_are_accepted() {
        assert_eq!(IdempotencyKey::from_header(Some(" order-1 ")).unwrap().as_str(), "order-1");
        let too_long = "x".repeat(201);
        for value in [None, Some(""), Some("  "), Some("two words"), Some("kéy"), Some(too_long.as_str())] {
            let err = IdempotencyKey::from_header(value).unwrap_err();
            assert_eq!(ApiError::from(err).status_code(), 400, "value {:?}", value);
        }
    }

    #[test]
    fn a_reused_key_is_a_409() {
        assert_eq!(ApiError::from(IdempotencyError::Conflict).status_code(), 409);
        assert_eq!(ApiError::from(IdempotencyError::Unfinished).status_code(), 500);
    }
}
