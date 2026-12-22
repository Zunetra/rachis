//! The codes a real Postgres sends for each failure. Run with `TEST_DATABASE_URL` set and `--include-ignored`.

mod common;

use common::fresh_database;
use rachis_api::{ApiError, DbError, DbResultExt};
use rachis_pg::{EnqueueError, IdempotencyError};
use sqlx::PgPool;

const TABLES: &str = "
    CREATE TABLE schools (id int PRIMARY KEY, name text NOT NULL CONSTRAINT schools_name_key UNIQUE);
    CREATE TABLE classes (
        id int PRIMARY KEY,
        school_id int NOT NULL CONSTRAINT classes_school_fkey REFERENCES schools (id) ON DELETE RESTRICT,
        seats int NOT NULL CONSTRAINT classes_seats_check CHECK (seats > 0)
    );
    CREATE TABLE lessons (
        id int PRIMARY KEY,
        class_id int NOT NULL CONSTRAINT lessons_class_fkey REFERENCES classes (id) DEFERRABLE INITIALLY DEFERRED
    );
    CREATE TABLE bookings (during int4range NOT NULL, CONSTRAINT bookings_no_overlap EXCLUDE USING gist (during WITH &&));
    INSERT INTO schools (id, name) VALUES (1, 'North'), (2, 'South');
    INSERT INTO classes (id, school_id, seats) VALUES (1, 1, 30);
    INSERT INTO lessons (id, class_id) VALUES (1, 1);
    INSERT INTO bookings (during) VALUES ('[1,5)');
";

async fn failure(pool: &PgPool, statement: &str) -> sqlx::Error {
    return sqlx::query(statement).execute(pool).await.unwrap_err();
}

fn assert_transient(err: sqlx::Error) {
    assert_eq!(DbError::of(&err), DbError::Transient, "{:?}", err);
    assert_eq!(ApiError::from(err).status_code(), 503);
}

// === Constraints

#[tokio::test]
#[ignore = "needs TEST_DATABASE_URL"]
async fn each_constraint_is_recognised_by_name() {
    let pool = fresh_database(TABLES).await;
    let cases = [
        (
            "INSERT INTO schools (id, name) VALUES (3, 'North')",
            DbError::Unique { constraint: Some("schools_name_key") },
            409,
        ),
        (
            "INSERT INTO classes (id, school_id, seats) VALUES (2, 99, 30)",
            DbError::ForeignKey { constraint: Some("classes_school_fkey") },
            409,
        ),
        // Error 23503 up to Postgres 17, and 23001 from 18.
        ("DELETE FROM schools WHERE id = 1", DbError::ForeignKey { constraint: Some("classes_school_fkey") }, 409),
        (
            "INSERT INTO classes (id, school_id, seats) VALUES (2, 1, 0)",
            DbError::Check { constraint: Some("classes_seats_check") },
            422,
        ),
        (
            "INSERT INTO bookings (during) VALUES ('[3,8)')",
            DbError::Exclusion { constraint: Some("bookings_no_overlap") },
            409,
        ),
        ("INSERT INTO schools (id) VALUES (3)", DbError::Other, 500),
    ];
    for (statement, expected, status) in cases {
        let err = failure(&pool, statement).await;
        assert_eq!(DbError::of(&err), expected, "{}", statement);
        assert_eq!(ApiError::from(err).status_code(), status, "{}", statement);
    }
}

#[tokio::test]
#[ignore = "needs TEST_DATABASE_URL"]
async fn a_deferred_constraint_is_answered_at_commit() {
    let pool = fresh_database(TABLES).await;
    for statement in ["INSERT INTO lessons (id, class_id) VALUES (2, 99)", "DELETE FROM classes WHERE id = 1"] {
        let mut tx = pool.begin().await.unwrap();
        sqlx::query(statement).execute(&mut *tx).await.unwrap();
        let err = tx.commit().await.unwrap_err();
        assert_eq!(DbError::of(&err), DbError::ForeignKey { constraint: Some("lessons_class_fkey") }, "{}", statement);
        assert_eq!(ApiError::from(err).status_code(), 409, "{}", statement);
    }
}

#[tokio::test]
#[ignore = "needs TEST_DATABASE_URL"]
async fn a_restricted_delete_can_be_answered_by_the_query() {
    let pool = fresh_database(TABLES).await;
    let err = sqlx::query("DELETE FROM schools WHERE id = 1")
        .execute(&pool)
        .await
        .on_foreign_key("This school still has classes.", "SCHOOL_IN_USE")
        .unwrap_err();
    assert_eq!((err.status_code(), err.public_message()), (409, "This school still has classes.".to_string()));
}

// === Transient errors

#[tokio::test]
#[ignore = "needs TEST_DATABASE_URL"]
async fn a_deadlock_is_transient() {
    let pool = fresh_database(TABLES).await;
    let lock = "SELECT id FROM schools WHERE id = $1 FOR UPDATE";
    let mut first = pool.begin().await.unwrap();
    let mut second = pool.begin().await.unwrap();
    sqlx::query(lock).bind(1).execute(&mut *first).await.unwrap();
    sqlx::query(lock).bind(2).execute(&mut *second).await.unwrap();

    let (one, two) =
        tokio::join!(sqlx::query(lock).bind(2).execute(&mut *first), sqlx::query(lock).bind(1).execute(&mut *second),);
    let mut errors: Vec<sqlx::Error> = [one, two].into_iter().filter_map(Result::err).collect();
    assert_eq!(errors.len(), 1, "Postgres cancels one side of a deadlock");
    assert_transient(errors.remove(0));
}

#[tokio::test]
#[ignore = "needs TEST_DATABASE_URL"]
async fn a_lock_timeout_is_transient() {
    let pool = fresh_database(TABLES).await;
    let mut holder = pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM schools WHERE id = 1 FOR UPDATE").execute(&mut *holder).await.unwrap();

    let mut waiter = pool.begin().await.unwrap();
    sqlx::query("SET LOCAL lock_timeout = '50ms'").execute(&mut *waiter).await.unwrap();
    let result = sqlx::query("SELECT id FROM schools WHERE id = 1 FOR UPDATE").execute(&mut *waiter).await;
    assert_transient(result.unwrap_err());
}

#[tokio::test]
#[ignore = "needs TEST_DATABASE_URL"]
async fn a_serialization_failure_is_transient() {
    let pool = fresh_database(TABLES).await;
    let mut tx = pool.begin().await.unwrap();
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ").execute(&mut *tx).await.unwrap();
    sqlx::query("SELECT id FROM schools").execute(&mut *tx).await.unwrap();

    sqlx::query("UPDATE schools SET name = 'East' WHERE id = 1").execute(&pool).await.unwrap();
    let result = sqlx::query("UPDATE schools SET name = 'West' WHERE id = 1").execute(&mut *tx).await;
    assert_transient(result.unwrap_err());
}

// === rachis-pg's own errors

#[test]
fn a_transient_error_in_our_tables_is_a_503() {
    assert_eq!(ApiError::from(EnqueueError::Database(sqlx::Error::PoolTimedOut)).status_code(), 503);
    assert_eq!(ApiError::from(IdempotencyError::Database(sqlx::Error::PoolTimedOut)).status_code(), 503);
}

#[tokio::test]
#[ignore = "needs TEST_DATABASE_URL"]
async fn a_constraint_failure_in_our_tables_stays_a_500() {
    let pool = fresh_database(TABLES).await;
    let duplicate = "INSERT INTO schools (id, name) VALUES (3, 'North')";
    let enqueue_error = EnqueueError::Database(failure(&pool, duplicate).await);
    let idempotency_error = IdempotencyError::Database(failure(&pool, duplicate).await);
    assert_eq!(ApiError::from(enqueue_error).status_code(), 500);
    assert_eq!(ApiError::from(idempotency_error).status_code(), 500);
}
