//! Background jobs and idempotency keys on Postgres.
//!
//! - [`enqueue`] and [`Worker`]: jobs saved with the change that caused them, then run with retries.
//! - [`IdempotencyKey`], [`begin_idempotent`] and [`finish_idempotent`]: a retried request applies once.
//! - [`Schedule`]: a job that repeats, and runs once however many workers there are.
//! - [`DeadJobHandler`]: tells your app when a job is given up.
//!
//! Your app owns its migrations. Copy [`JOBS_SQL`], [`SCHEDULES_SQL`] and [`IDEMPOTENCY_SQL`] into one, and add
//! whatever schema or row level security it uses. Tables are found through the `search_path`.
// The README is the guide. Including it here puts it on docs.rs and compiles its examples as doctests.
#![cfg_attr(all(feature = "actix", feature = "axum"), doc = include_str!("../README.md"))]

mod idempotency;
mod jobs;
mod schedule;
mod worker;

pub use idempotency::{
    IDEMPOTENCY_HOURS, IDEMPOTENCY_SQL, Idempotency, IdempotencyError, IdempotencyKey, begin_idempotent,
    finish_idempotent, purge_idempotency_keys,
};
pub use jobs::{
    DeadJobHandler, EnqueueError, JOBS_SQL, Job, JobError, JobHandler, JobOptions, enqueue, purge_done_jobs,
};
pub use schedule::{InvalidTime, SCHEDULES_SQL, Schedule, ScheduledRun, Weekday};
pub use worker::{Worker, WorkerConfig};
