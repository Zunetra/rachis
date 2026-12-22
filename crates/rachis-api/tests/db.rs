//! How each kind of database error is classified and answered, using a stand-in for the driver's error.
#![cfg(feature = "sqlx")]

use std::borrow::Cow;
use std::error::Error as StdError;
use std::fmt;

use rachis_api::{ApiError, DbError, DbResultExt};
use serde_json::{Value, json};
use sqlx::error::{DatabaseError, ErrorKind};

#[derive(Debug)]
struct FakeDbError {
    code: &'static str,
}

impl fmt::Display for FakeDbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        return write!(f, "secret detail about suppliers");
    }
}

impl StdError for FakeDbError {}

impl DatabaseError for FakeDbError {
    fn message(&self) -> &str {
        return "secret detail about suppliers";
    }

    fn code(&self) -> Option<Cow<'_, str>> {
        return Some(Cow::Borrowed(self.code));
    }

    fn constraint(&self) -> Option<&str> {
        return Some("suppliers_code_key");
    }

    fn table(&self) -> Option<&str> {
        return Some("suppliers");
    }

    // The same mapping as sqlx's Postgres driver.
    fn kind(&self) -> ErrorKind {
        return match self.code {
            "23505" => ErrorKind::UniqueViolation,
            "23503" => ErrorKind::ForeignKeyViolation,
            "23502" => ErrorKind::NotNullViolation,
            "23514" => ErrorKind::CheckViolation,
            _ => ErrorKind::Other,
        };
    }

    fn as_error(&self) -> &(dyn StdError + Send + Sync + 'static) {
        return self;
    }

    fn as_error_mut(&mut self) -> &mut (dyn StdError + Send + Sync + 'static) {
        return self;
    }

    fn into_error(self: Box<Self>) -> Box<dyn StdError + Send + Sync + 'static> {
        return self;
    }
}

fn db_error(code: &'static str) -> sqlx::Error {
    return sqlx::Error::Database(Box::new(FakeDbError { code }));
}

fn failed(code: &'static str) -> Result<(), sqlx::Error> {
    return Err(db_error(code));
}

fn answer(err: ApiError) -> (u16, Value, Option<u64>) {
    let rendered = err.render();
    return (rendered.status, serde_json::to_value(&rendered.body).unwrap(), rendered.retry_after_secs);
}

// === Defaults

#[test]
fn constraint_failures_are_the_callers_fault() {
    let cases = [
        ("23505", 409, "ALREADY_EXISTS"),
        ("23503", 409, "REFERENCE_CONFLICT"),
        ("23001", 409, "REFERENCE_CONFLICT"),
        ("23P01", 409, "RECORD_CONFLICT"),
        ("23514", 422, "INVALID_VALUE"),
    ];
    for (db_code, status, code) in cases {
        let (got_status, body, retry_after) = answer(ApiError::from(db_error(db_code)));
        assert_eq!((got_status, &body["code"]), (status, &json!(code)), "database code {}", db_code);
        assert_eq!(retry_after, None, "database code {}", db_code);
        assert!(!body.to_string().contains("suppliers"), "database code {} leaked a name", db_code);
    }
}

#[test]
fn transient_failures_ask_for_a_retry() {
    let mut errors: Vec<sqlx::Error> = ["40001", "40P01", "55P03", "53300", "57P03"].map(db_error).into();
    errors.push(sqlx::Error::PoolTimedOut);
    for err in errors {
        let label = format!("{:?}", err);
        let (status, body, retry_after) = answer(ApiError::from(err));
        assert_eq!((status, &body["code"], retry_after), (503, &json!("TRY_AGAIN"), Some(1)), "{}", label);
    }
}

#[test]
fn everything_else_is_a_plain_500() {
    let lost_connection = sqlx::Error::Io(std::io::Error::from(std::io::ErrorKind::ConnectionReset));
    // Not null, syntax error, then errors that never came from the database.
    for err in [db_error("23502"), db_error("42601"), sqlx::Error::RowNotFound, lost_connection] {
        let label = format!("{:?}", err);
        let (status, body, _) = answer(ApiError::from(err));
        assert_eq!(status, 500, "{}", label);
        assert_eq!(body, json!({ "message": "Something went wrong.", "success": false }), "{}", label);
    }
}

// === Explicit answers

#[test]
fn a_query_can_match_on_the_constraint() {
    let err = db_error("23505");
    assert_eq!(DbError::of(&err), DbError::Unique { constraint: Some("suppliers_code_key") });
}

#[test]
fn helpers_answer_the_failure_they_name() {
    let (status, body, _) = answer(failed("23505").on_unique("That code is taken.", "CODE_TAKEN").unwrap_err());
    assert_eq!(status, 409);
    assert_eq!(body, json!({ "message": "That code is taken.", "success": false, "code": "CODE_TAKEN" }));

    for db_code in ["23503", "23001"] {
        let (status, body, _) = answer(failed(db_code).on_foreign_key("Still in use.", "STILL_IN_USE").unwrap_err());
        assert_eq!((status, &body["code"]), (409, &json!("STILL_IN_USE")), "database code {}", db_code);
    }

    let (status, body, _) = answer(failed("23514").on_check("Enter at least 1.", "TOO_FEW").unwrap_err());
    assert_eq!((status, &body["code"]), (422, &json!("TOO_FEW")));
}

#[test]
fn helpers_leave_other_failures_to_the_default() {
    let (status, body, _) = answer(failed("23514").on_unique("That code is taken.", "CODE_TAKEN").unwrap_err());
    assert_eq!((status, &body["code"]), (422, &json!("INVALID_VALUE")));

    let ok: Result<u8, sqlx::Error> = Ok(7);
    assert_eq!(ok.on_unique("That code is taken.", "CODE_TAKEN").unwrap(), 7);
}
