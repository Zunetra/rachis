use std::error::Error;
use std::time::Duration;

use rachis_api::{ApiError, DbError};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use sqlx::PgConnection;
use uuid::Uuid;

/// The table and indexes jobs need. Copy it into your own migration.
pub const JOBS_SQL: &str = include_str!("../sql/jobs.sql");

// === Enqueueing

/// How a job runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobOptions {
    /// Wait this long before the first attempt.
    pub delay: Duration,
    /// Attempts before the job is given up as `dead`. At least 1.
    pub max_attempts: u32,
    /// Enqueues nothing when this kind already has a job with the same key.
    ///
    /// Finished jobs count too, until [`purge_done_jobs`] removes them.
    pub dedupe_key: Option<String>,
}

impl Default for JobOptions {
    /// Runs at once, five attempts, no dedupe key.
    fn default() -> Self {
        return JobOptions { delay: Duration::ZERO, max_attempts: 5, dedupe_key: None };
    }
}

/// A job could not be saved.
#[derive(Debug, thiserror::Error)]
pub enum EnqueueError {
    /// The payload does not serialize to JSON.
    #[error("job payload could not be encoded: {0}")]
    Payload(#[from] serde_json::Error),
    /// The database refused it.
    #[error("job could not be saved: {0}")]
    Database(#[from] sqlx::Error),
}

// A constraint failure on the jobs table is not the caller's fault, so it stays a 500.
impl From<EnqueueError> for ApiError {
    fn from(err: EnqueueError) -> Self {
        return match err {
            EnqueueError::Database(source) if DbError::of(&source) == DbError::Transient => ApiError::from(source),
            other => ApiError::internal(other),
        };
    }
}

/// Saves a job and returns its id, or `None` when the dedupe key is already taken.
///
/// Pass the transaction that makes the change, so the job exists only if the change does.
pub async fn enqueue<P: Serialize>(
    conn: &mut PgConnection,
    kind: &str,
    payload: &P,
    options: JobOptions,
) -> Result<Option<Uuid>, EnqueueError> {
    let payload = serde_json::to_value(payload)?;
    let max_attempts = i32::try_from(options.max_attempts.max(1)).unwrap_or(i32::MAX);
    let id: Option<Uuid> = sqlx::query_scalar(
        "INSERT INTO rachis_jobs (id, kind, payload, max_attempts, dedupe_key, run_at)
         VALUES ($1, $2, $3, $4, $5, now() + make_interval(secs => $6))
         ON CONFLICT (kind, dedupe_key) WHERE dedupe_key IS NOT NULL DO NOTHING
         RETURNING id",
    )
    .bind(Uuid::now_v7())
    .bind(kind)
    .bind(payload)
    .bind(max_attempts)
    .bind(options.dedupe_key)
    .bind(options.delay.as_secs_f64())
    .fetch_optional(&mut *conn)
    .await?;
    return Ok(id);
}

/// Deletes jobs that finished longer ago than `older_than`, and returns how many.
///
/// Dead jobs are kept, so someone can still look at what went wrong.
pub async fn purge_done_jobs(conn: &mut PgConnection, older_than: Duration) -> Result<u64, sqlx::Error> {
    let result = sqlx::query(
        "DELETE FROM rachis_jobs WHERE status = 'done' AND finished_at < now() - make_interval(secs => $1)",
    )
    .bind(older_than.as_secs_f64())
    .execute(&mut *conn)
    .await?;
    return Ok(result.rows_affected());
}

// === Handling

/// A claimed job, as its handler sees it.
#[derive(Debug, Clone)]
pub struct Job {
    /// The same on every attempt, so it can be used to recognise a repeat.
    pub id: Uuid,
    /// The name it was enqueued under.
    pub kind: String,
    /// The payload it was enqueued with.
    pub payload: Value,
    /// 1 on the first attempt.
    pub attempt: u32,
    /// The attempt after which it is given up.
    pub max_attempts: u32,
}

impl Job {
    /// The payload as `T`. A payload that does not fit will never fit, so that is a fatal error.
    pub fn parse<T: DeserializeOwned>(&self) -> Result<T, JobError> {
        return serde_json::from_value(self.payload.clone())
            .map_err(|err| JobError::fatal(format!("unreadable payload: {}", err)));
    }
}

/// Why an attempt failed. The message is stored with the job, so keep secrets out of it.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{message}")]
pub struct JobError {
    pub(crate) message: String,
    pub(crate) retry: bool,
    pub(crate) wait: Duration,
}

impl JobError {
    /// Worth another attempt, such as a provider that is down.
    pub fn retry(message: impl Into<String>) -> Self {
        return JobError { message: message.into(), retry: true, wait: Duration::ZERO };
    }

    /// Worth another attempt, but not before `wait`, such as when a provider says how long to stay away.
    ///
    /// The usual wait still applies when it is longer.
    pub fn retry_after(message: impl Into<String>, wait: Duration) -> Self {
        return JobError { message: message.into(), retry: true, wait };
    }

    /// Never going to work, so the job is given up at once.
    pub fn fatal(message: impl Into<String>) -> Self {
        return JobError { message: message.into(), retry: false, wait: Duration::ZERO };
    }
}

/// Runs one kind of job.
///
/// Delivery is at least once: a worker can stop after the work but before recording it.
/// Every handler must be safe to run twice for the same [`Job::id`].
#[async_trait::async_trait]
pub trait JobHandler: Send + Sync {
    /// Does the work. A panic counts as [`JobError::retry`].
    async fn run(&self, job: &Job) -> Result<(), JobError>;
}

/// Told when a job is given up, so the app can raise its own alert. Set it with [`Worker::on_dead`](crate::Worker::on_dead).
#[async_trait::async_trait]
pub trait DeadJobHandler: Send + Sync {
    /// Runs in the transaction that marks the job `dead`, so what it saves through `conn` is saved with that mark.
    ///
    /// Only write to the database here. To call a provider, enqueue another job.
    /// An error undoes what this saved and is logged, and the job is still marked `dead`.
    /// After a panic or a lost connection the job is not marked yet, so this runs again.
    async fn job_died(
        &self,
        conn: &mut PgConnection,
        job: &Job,
        last_error: &str,
    ) -> Result<(), Box<dyn Error + Send + Sync>>;
}
