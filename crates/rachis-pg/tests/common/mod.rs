//! A fresh schema per test, so tests never see each other's rows.

use sqlx::postgres::PgPoolOptions;
use sqlx::{Connection, PgConnection, PgPool};
use uuid::Uuid;

pub async fn fresh_database(tables: &str) -> PgPool {
    let url = std::env::var("TEST_DATABASE_URL").expect("set TEST_DATABASE_URL to a throwaway Postgres database");
    let schema = format!("rachis_{}", Uuid::now_v7().simple());

    let mut admin = PgConnection::connect(&url).await.unwrap();
    sqlx::raw_sql(&format!("CREATE SCHEMA {}", schema)).execute(&mut admin).await.unwrap();

    let use_schema = format!("SET search_path TO {}", schema);
    let pool = PgPoolOptions::new()
        .max_connections(10)
        .after_connect(move |conn, _| {
            let use_schema = use_schema.clone();
            return Box::pin(async move {
                sqlx::query(&use_schema).execute(&mut *conn).await?;
                return Ok(());
            });
        })
        .connect(&url)
        .await
        .unwrap();
    sqlx::raw_sql(tables).execute(&pool).await.unwrap();
    return pool;
}
