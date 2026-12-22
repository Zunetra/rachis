use sqlx::error::ErrorKind;

use crate::codes;
use crate::error::ApiError;

const RETRY_AFTER_SECS: u64 = 1;

// === DbError

/// What a [`sqlx::Error`] means to the caller, for choosing an answer with `match`.
///
/// `constraint` is the constraint's name. Only Postgres reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum DbError<'a> {
    /// A record with the same unique value already exists.
    Unique {
        /// The unique constraint or index.
        constraint: Option<&'a str>,
    },
    /// The record points at one that does not exist, or is still in use by another.
    ///
    /// Databases do not reliably say which, but the query that failed usually does.
    ForeignKey {
        /// The foreign key.
        constraint: Option<&'a str>,
    },
    /// A Postgres exclusion constraint, such as one against overlapping bookings.
    Exclusion {
        /// The exclusion constraint.
        constraint: Option<&'a str>,
    },
    /// A value broke a check constraint.
    Check {
        /// The check constraint.
        constraint: Option<&'a str>,
    },
    /// Nothing was changed, and the same transaction may succeed if it is run again.
    Transient,
    /// Anything else. Treat it as a server fault.
    Other,
}

impl<'a> DbError<'a> {
    /// Classifies `err`.
    pub fn of(err: &'a sqlx::Error) -> Self {
        let db_err = match err {
            sqlx::Error::Database(db_err) => db_err,
            sqlx::Error::PoolTimedOut => return DbError::Transient,
            _ => return DbError::Other,
        };
        let constraint = db_err.constraint();

        match db_err.code().as_deref() {
            // Postgres 18 reports ON DELETE RESTRICT as 23001, which sqlx does not count as a foreign key error.
            Some("23001") => return DbError::ForeignKey { constraint },
            Some("23P01") => return DbError::Exclusion { constraint },
            // Serialization failure, deadlock, lock timeout, too many connections, and still starting up.
            Some("40001" | "40P01" | "55P03" | "53300" | "57P03") => return DbError::Transient,
            _ => {}
        }

        return match db_err.kind() {
            ErrorKind::UniqueViolation => DbError::Unique { constraint },
            ErrorKind::ForeignKeyViolation => DbError::ForeignKey { constraint },
            ErrorKind::CheckViolation => DbError::Check { constraint },
            _ => DbError::Other,
        };
    }
}

// === Conversion

/// The default answer for a database error that the query did not handle itself.
///
/// Constraint failures become a 409 or 422, transient errors a 503, and everything else a 500.
/// The client never sees a table, column or constraint name.
impl From<sqlx::Error> for ApiError {
    fn from(err: sqlx::Error) -> Self {
        let answer = match DbError::of(&err) {
            DbError::Unique { .. } => {
                ApiError::conflict_with_code("A record with these details already exists.", codes::ALREADY_EXISTS)
            }
            DbError::ForeignKey { .. } => {
                ApiError::conflict_with_code("A related record is missing or still in use.", codes::REFERENCE_CONFLICT)
            }
            DbError::Exclusion { .. } => {
                ApiError::conflict_with_code("This conflicts with an existing record.", codes::RECORD_CONFLICT)
            }
            DbError::Check { .. } => {
                ApiError::unprocessable_entity_with_code("A value is not allowed.", codes::INVALID_VALUE)
            }
            DbError::Transient => ApiError::ServiceUnavailable {
                message: "The service is busy. Please try again.".to_string(),
                code: Some(codes::TRY_AGAIN),
                retry_after_secs: Some(RETRY_AFTER_SECS),
            },
            DbError::Other => return ApiError::Internal(err.to_string()),
        };
        log_database_error(&err, answer.status_code());
        return answer;
    }
}

// The database's own message is left out because MySQL puts the rejected value in it.
fn log_database_error(err: &sqlx::Error, status: u16) {
    let db_err = err.as_database_error();
    let code = db_err.and_then(|db_err| db_err.code());
    tracing::warn!(
        status,
        db_code = code.as_deref().unwrap_or("none"),
        table = db_err.and_then(|db_err| db_err.table()).unwrap_or("unknown"),
        constraint = db_err.and_then(|db_err| db_err.constraint()).unwrap_or("unknown"),
        "Database error not handled by the query"
    );
}

// === DbResultExt

/// Names the one constraint failure a query expects. Any other error gets the default answer.
///
/// When a query can fail in several ways, `match` on [`DbError::of`] instead.
pub trait DbResultExt<T> {
    /// 409 with this message and code when the record already exists.
    fn on_unique(self, message: impl Into<String>, code: &'static str) -> Result<T, ApiError>;

    /// 409 with this message and code when a related record is missing or still in use.
    fn on_foreign_key(self, message: impl Into<String>, code: &'static str) -> Result<T, ApiError>;

    /// 422 with this message and code when a value breaks a check constraint.
    fn on_check(self, message: impl Into<String>, code: &'static str) -> Result<T, ApiError>;
}

impl<T> DbResultExt<T> for Result<T, sqlx::Error> {
    fn on_unique(self, message: impl Into<String>, code: &'static str) -> Result<T, ApiError> {
        return self.map_err(|err| match DbError::of(&err) {
            DbError::Unique { .. } => ApiError::conflict_with_code(message, code),
            _ => ApiError::from(err),
        });
    }

    fn on_foreign_key(self, message: impl Into<String>, code: &'static str) -> Result<T, ApiError> {
        return self.map_err(|err| match DbError::of(&err) {
            DbError::ForeignKey { .. } => ApiError::conflict_with_code(message, code),
            _ => ApiError::from(err),
        });
    }

    fn on_check(self, message: impl Into<String>, code: &'static str) -> Result<T, ApiError> {
        return self.map_err(|err| match DbError::of(&err) {
            DbError::Check { .. } => ApiError::unprocessable_entity_with_code(message, code),
            _ => ApiError::from(err),
        });
    }
}
