//! Background jobs and idempotency keys on Postgres.
//!
//! - [`enqueue`] and [`Worker`]: jobs saved with the change that caused them, then run with retries.
//! - [`IdempotencyKey`], [`begin_idempotent`] and [`finish_idempotent`]: a retried request applies once.
//!
//! Your app owns its migrations. Copy [`JOBS_SQL`] and [`IDEMPOTENCY_SQL`] into one, and add
//! whatever schema or row level security it uses. Tables are found through the `search_path`.
// The README is the guide. Including it here puts it on docs.rs and compiles its examples as doctests.
#![cfg_attr(all(feature = "actix", feature = "axum"), doc = include_str!("../README.md"))]

mod idempotency;
mod jobs;
mod worker;

pub use idempotency::{
    IDEMPOTENCY_HOURS, IDEMPOTENCY_SQL, Idempotency, IdempotencyError, IdempotencyKey, begin_idempotent,
    finish_idempotent, purge_idempotency_keys,
};
pub use jobs::{EnqueueError, JOBS_SQL, Job, JobError, JobHandler, JobOptions, enqueue, purge_done_jobs};
pub use worker::{Worker, WorkerConfig};
