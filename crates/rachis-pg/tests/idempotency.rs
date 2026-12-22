//! Idempotency keys against a real Postgres. Run with `TEST_DATABASE_URL` set and `--include-ignored`.

mod common;

use std::time::Duration;

use common::fresh_database;
use rachis_pg::{
    IDEMPOTENCY_SQL, Idempotency, IdempotencyError, IdempotencyKey, begin_idempotent, finish_idempotent,
    purge_idempotency_keys,
};
use serde_json::json;

fn key() -> IdempotencyKey {
    return IdempotencyKey::from_header(Some("order-1")).unwrap();
}

fn stored() -> Idempotency {
    return Idempotency::Replay { status: 201, response: json!({ "id": 1 }) };
}

#[tokio::test]
#[ignore = "needs TEST_DATABASE_URL"]
async fn a_repeat_gets_the_stored_answer_within_its_scope() {
    let pool = fresh_database(IDEMPOTENCY_SQL).await;
    let mut tx = pool.begin().await.unwrap();
    assert_eq!(begin_idempotent(&mut tx, "client-a", &key(), b"body").await.unwrap(), Idempotency::Fresh);
    finish_idempotent(&mut tx, "client-a", &key(), 201, &json!({ "id": 1 })).await.unwrap();
    tx.commit().await.unwrap();

    let mut tx = pool.begin().await.unwrap();
    assert_eq!(begin_idempotent(&mut tx, "client-a", &key(), b"body").await.unwrap(), stored());
    let changed = begin_idempotent(&mut tx, "client-a", &key(), b"other body").await;
    assert!(matches!(changed, Err(IdempotencyError::Conflict)));
    assert_eq!(begin_idempotent(&mut tx, "client-b", &key(), b"body").await.unwrap(), Idempotency::Fresh);
}

#[tokio::test]
#[ignore = "needs TEST_DATABASE_URL"]
async fn a_second_request_waits_for_the_first() {
    let pool = fresh_database(IDEMPOTENCY_SQL).await;
    let mut first = pool.begin().await.unwrap();
    begin_idempotent(&mut first, "client", &key(), b"body").await.unwrap();

    let other_pool = pool.clone();
    let second = tokio::spawn(async move {
        let mut tx = other_pool.begin().await.unwrap();
        return begin_idempotent(&mut tx, "client", &key(), b"body").await.unwrap();
    });
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(!second.is_finished());

    finish_idempotent(&mut first, "client", &key(), 201, &json!({ "id": 1 })).await.unwrap();
    first.commit().await.unwrap();
    assert_eq!(second.await.unwrap(), stored());
}

#[tokio::test]
#[ignore = "needs TEST_DATABASE_URL"]
async fn a_failed_request_frees_its_key() {
    let pool = fresh_database(IDEMPOTENCY_SQL).await;
    let mut tx = pool.begin().await.unwrap();
    begin_idempotent(&mut tx, "client", &key(), b"body").await.unwrap();
    tx.rollback().await.unwrap();

    let mut tx = pool.begin().await.unwrap();
    assert_eq!(begin_idempotent(&mut tx, "client", &key(), b"fixed body").await.unwrap(), Idempotency::Fresh);
}

#[tokio::test]
#[ignore = "needs TEST_DATABASE_URL"]
async fn an_unfinished_key_is_an_error_and_an_old_one_starts_again() {
    let pool = fresh_database(IDEMPOTENCY_SQL).await;
    let mut conn = pool.acquire().await.unwrap();
    begin_idempotent(&mut conn, "client", &key(), b"body").await.unwrap();
    let repeat = begin_idempotent(&mut conn, "client", &key(), b"body").await;
    assert!(matches!(repeat, Err(IdempotencyError::Unfinished)));

    let age = "UPDATE rachis_idempotency SET created_at = now() - interval '25 hours'";
    sqlx::query(age).execute(&mut *conn).await.unwrap();
    assert_eq!(begin_idempotent(&mut conn, "client", &key(), b"new body").await.unwrap(), Idempotency::Fresh);

    assert_eq!(purge_idempotency_keys(&mut conn).await.unwrap(), 0);
    sqlx::query(age).execute(&mut *conn).await.unwrap();
    assert_eq!(purge_idempotency_keys(&mut conn).await.unwrap(), 1);
}
