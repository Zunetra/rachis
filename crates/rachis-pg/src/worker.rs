use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::pin::pin;
use std::sync::Arc;
use std::time::Duration;

use sqlx::postgres::{PgArguments, PgRow};
use sqlx::query::Query;
use sqlx::{Connection, PgConnection, PgPool, Postgres, Row};
use tokio::task::JoinSet;
use tokio::time::{Instant, interval_at, sleep};
use uuid::Uuid;

use crate::jobs::{DeadJobHandler, EnqueueError, Job, JobError, JobHandler};
use crate::schedule::{Schedule, enqueue_due_run, register_schedule};

const MAX_STORED_ERROR_CHARS: usize = 2000;
const ABANDONED_ERROR: &str = "The worker stopped before finishing the last attempt";

// === WorkerConfig

/// How a [`Worker`] claims and retries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkerConfig {
    /// Jobs run at once.
    pub concurrency: usize,
    /// How often to look for jobs while there is room for more.
    pub poll_interval: Duration,
    /// How long a claim lasts without being renewed. A running job renews its own claim,
    /// so this is only how long a job waits after its worker dies.
    pub lease: Duration,
    /// Wait before the second attempt. Each later wait doubles.
    pub first_retry: Duration,
    /// The longest wait between attempts.
    pub longest_retry: Duration,
}

impl Default for WorkerConfig {
    /// Four jobs at once, a look every 2 seconds, a 1 minute lease, and retries from 10 seconds to 1 hour.
    fn default() -> Self {
        return WorkerConfig {
            concurrency: 4,
            poll_interval: Duration::from_secs(2),
            lease: Duration::from_secs(60),
            first_retry: Duration::from_secs(10),
            longest_retry: Duration::from_secs(3600),
        };
    }
}

// === Worker

/// Claims due jobs and runs them. Any number may run at once, in one process or many.
#[derive(Clone)]
pub struct Worker {
    pool: PgPool,
    config: WorkerConfig,
    handlers: HashMap<String, Arc<dyn JobHandler>>,
    schedules: HashMap<String, Schedule>,
    dead_job_handler: Option<Arc<dyn DeadJobHandler>>,
}

struct Claim {
    job: Job,
    token: Uuid,
}

impl Worker {
    /// A worker with no handlers yet.
    pub fn new(pool: PgPool, config: WorkerConfig) -> Self {
        return Worker { pool, config, handlers: HashMap::new(), schedules: HashMap::new(), dead_job_handler: None };
    }

    /// Runs jobs of `kind` with `handler`. Kinds without a handler are left for other workers.
    pub fn handle(mut self, kind: impl Into<String>, handler: impl JobHandler + 'static) -> Self {
        self.handlers.insert(kind.into(), Arc::new(handler));
        return self;
    }

    /// Saves a job of `kind` each time `schedule` is due, with a [`ScheduledRun`](crate::ScheduledRun) payload.
    ///
    /// Give every worker the same schedules: each run is still saved once. Runs missed while no
    /// worker was up become a single late one. Needs the table in [`SCHEDULES_SQL`](crate::SCHEDULES_SQL).
    pub fn schedule(mut self, kind: impl Into<String>, schedule: Schedule) -> Self {
        self.schedules.insert(kind.into(), schedule);
        return self;
    }

    /// Calls `handler` when a job this worker handles is given up, including one whose worker
    /// stopped during its last attempt.
    pub fn on_dead(mut self, handler: impl DeadJobHandler + 'static) -> Self {
        self.dead_job_handler = Some(Arc::new(handler));
        return self;
    }

    /// Runs until `shutdown` completes, then stops claiming and finishes the jobs it holds.
    pub async fn run<F: Future<Output = ()>>(self, shutdown: F) {
        let concurrency = self.config.concurrency.max(1);
        let mut shutdown = pin!(shutdown);
        let mut running: JoinSet<()> = JoinSet::new();
        let mut registered = HashSet::new();
        loop {
            while running.try_join_next().is_some() {}
            self.run_schedules(&mut registered).await;
            if running.len() < concurrency {
                match self.claim(concurrency - running.len()).await {
                    Ok(claims) => self.start(claims, &mut running),
                    Err(err) => tracing::error!(error = %err, "Could not claim jobs, trying again"),
                }
            }
            let has_room = running.len() < concurrency;
            tokio::select! {
                biased;
                _ = &mut shutdown => break,
                _ = running.join_next(), if !running.is_empty() => {},
                _ = sleep(self.config.poll_interval), if has_room => {},
            }
        }
        while running.join_next().await.is_some() {}
    }

    /// Saves the scheduled jobs that are due, claims one batch, waits for it to finish and returns how many jobs it held.
    ///
    /// For tests, and for apps that run jobs from a schedule instead of a long-lived worker.
    pub async fn run_once(&self) -> Result<usize, sqlx::Error> {
        self.run_schedules(&mut HashSet::new()).await;
        let claims = self.claim(self.config.concurrency.max(1)).await?;
        let claimed = claims.len();
        let mut running = JoinSet::new();
        self.start(claims, &mut running);
        while running.join_next().await.is_some() {}
        return Ok(claimed);
    }

    fn start(&self, claims: Vec<Claim>, running: &mut JoinSet<()>) {
        for claim in claims {
            let worker = self.clone();
            running.spawn(async move { worker.execute(claim).await });
        }
    }

    // === Schedules

    // One broken schedule, such as an unknown time zone, must not stop the others or the jobs.
    async fn run_schedules(&self, registered: &mut HashSet<String>) {
        for (kind, schedule) in &self.schedules {
            if let Err(err) = self.run_schedule(kind, schedule, registered).await {
                tracing::error!(error = %err, kind, "Could not run a schedule, trying again");
            }
        }
    }

    async fn run_schedule(
        &self,
        kind: &str,
        schedule: &Schedule,
        registered: &mut HashSet<String>,
    ) -> Result<(), EnqueueError> {
        if !registered.contains(kind) {
            register_schedule(&self.pool, kind, schedule).await?;
            registered.insert(kind.to_string());
        }
        return enqueue_due_run(&self.pool, kind, schedule).await;
    }

    // === Claims

    // The claim commits before any job runs, so a slow handler never holds a lock or a connection.
    async fn claim(&self, limit: usize) -> Result<Vec<Claim>, sqlx::Error> {
        let kinds: Vec<String> = self.handlers.keys().cloned().collect();
        self.give_up_abandoned_jobs(&kinds).await?;

        let mut tx = self.pool.begin().await?;
        let token = Uuid::now_v7();
        let rows = sqlx::query(
            "WITH due AS (
                SELECT id FROM rachis_jobs
                WHERE kind = ANY($1) AND attempts < max_attempts
                  AND ((status = 'queued' AND run_at <= now()) OR (status = 'running' AND claimed_until < now()))
                ORDER BY run_at
                LIMIT $2
                FOR UPDATE SKIP LOCKED
             )
             UPDATE rachis_jobs j
             SET status = 'running', attempts = j.attempts + 1, claim_token = $3,
                 claimed_until = now() + make_interval(secs => $4)
             FROM due WHERE j.id = due.id
             RETURNING j.id, j.kind, j.payload, j.attempts, j.max_attempts",
        )
        .bind(&kinds)
        .bind(i64::try_from(limit).unwrap_or(i64::MAX))
        .bind(token)
        .bind(self.config.lease.as_secs_f64())
        .fetch_all(&mut *tx)
        .await?;

        let mut claims = Vec::with_capacity(rows.len());
        for row in &rows {
            claims.push(Claim { job: job_from_row(row)?, token });
        }
        tx.commit().await?;
        return Ok(claims);
    }

    async fn renew(&self, claim: &Claim) -> Result<bool, sqlx::Error> {
        let result = sqlx::query(
            "UPDATE rachis_jobs SET claimed_until = now() + make_interval(secs => $3)
             WHERE id = $1 AND claim_token = $2",
        )
        .bind(claim.job.id)
        .bind(claim.token)
        .bind(self.config.lease.as_secs_f64())
        .execute(&self.pool)
        .await?;
        return Ok(result.rows_affected() == 1);
    }

    // === Running

    async fn execute(&self, claim: Claim) {
        let Some(outcome) = self.run_handler(&claim).await else {
            tracing::warn!(job_id = %claim.job.id, kind = claim.job.kind, "Job claim was lost, leaving it to its new owner");
            return;
        };
        match self.record(&claim, outcome).await {
            Ok(true) => {}
            Ok(false) => {
                tracing::warn!(job_id = %claim.job.id, kind = claim.job.kind, "Job claim was lost before it was recorded")
            }
            Err(err) => {
                tracing::error!(error = %err, job_id = %claim.job.id, kind = claim.job.kind, "Could not record a job, it will run again")
            }
        }
    }

    // `None` means another worker owns the job now, so this attempt was stopped.
    async fn run_handler(&self, claim: &Claim) -> Option<Result<(), JobError>> {
        let Some(handler) = self.handlers.get(&claim.job.kind).cloned() else {
            return Some(Err(JobError::retry("no handler for this kind")));
        };
        let job = claim.job.clone();
        // Its own task, so a panic is caught and dropping the set stops the handler.
        let mut attempt = JoinSet::new();
        attempt.spawn(async move { handler.run(&job).await });

        let renew_every = (self.config.lease / 3).max(Duration::from_millis(10));
        let mut heartbeat = interval_at(Instant::now() + renew_every, renew_every);
        loop {
            tokio::select! {
                finished = attempt.join_next() => {
                    return Some(match finished {
                        Some(Ok(outcome)) => outcome,
                        _ => Err(JobError::retry("the handler panicked")),
                    });
                }
                _ = heartbeat.tick() => match self.renew(claim).await {
                    Ok(true) => {}
                    Ok(false) => return None,
                    Err(err) => tracing::warn!(error = %err, job_id = %claim.job.id, "Could not renew a job claim"),
                },
            }
        }
    }

    // Every update names the claim token, so a worker that lost the job changes nothing.
    async fn record(&self, claim: &Claim, outcome: Result<(), JobError>) -> Result<bool, sqlx::Error> {
        let job = &claim.job;
        let query: Query<'_, Postgres, PgArguments> = match outcome {
            Ok(()) => sqlx::query(
                "UPDATE rachis_jobs
                 SET status = 'done', finished_at = now(), claim_token = NULL, claimed_until = NULL, last_error = NULL
                 WHERE id = $1 AND claim_token = $2",
            )
            .bind(job.id)
            .bind(claim.token),
            Err(err) if err.retry && job.attempt < job.max_attempts => {
                let delay = retry_delay(&self.config, job.attempt, rand::random::<f64>()).max(err.wait);
                tracing::warn!(error = %err, job_id = %job.id, kind = job.kind, attempt = job.attempt, "Job failed, will retry");
                sqlx::query(
                    "UPDATE rachis_jobs
                     SET status = 'queued', run_at = now() + make_interval(secs => $4), claim_token = NULL,
                         claimed_until = NULL, last_error = $3
                     WHERE id = $1 AND claim_token = $2",
                )
                .bind(job.id)
                .bind(claim.token)
                .bind(storable(&err.message))
                .bind(delay.as_secs_f64())
            }
            Err(err) => return self.give_up(claim, &err).await,
        };
        return Ok(query.execute(&self.pool).await?.rows_affected() == 1);
    }

    // === Giving up

    async fn give_up(&self, claim: &Claim, err: &JobError) -> Result<bool, sqlx::Error> {
        let job = &claim.job;
        tracing::error!(error = %err, job_id = %job.id, kind = job.kind, attempt = job.attempt, "Job failed for good");
        let last_error = storable(&err.message);
        let mut tx = self.pool.begin().await?;
        let result = sqlx::query(
            "UPDATE rachis_jobs
             SET status = 'dead', finished_at = now(), claim_token = NULL, claimed_until = NULL, last_error = $3
             WHERE id = $1 AND claim_token = $2",
        )
        .bind(job.id)
        .bind(claim.token)
        .bind(&last_error)
        .execute(&mut *tx)
        .await?;
        let still_owned = result.rows_affected() == 1;
        if still_owned {
            self.report_dead_job(&mut tx, job, &last_error).await?;
        }
        tx.commit().await?;
        return Ok(still_owned);
    }

    // Its own task, so a panic in the app's handler cannot stop the worker from claiming other jobs.
    async fn give_up_abandoned_jobs(&self, kinds: &[String]) -> Result<(), sqlx::Error> {
        let worker = self.clone();
        let kinds = kinds.to_vec();
        let mut task = JoinSet::new();
        task.spawn(async move { worker.mark_abandoned_jobs_dead(&kinds).await });
        if let Some(Ok(result)) = task.join_next().await {
            return result;
        }
        tracing::error!("The dead job handler panicked, its jobs will be tried again");
        return Ok(());
    }

    // One job per transaction, so a handler that panics on one of them does not hold back the rest already done.
    async fn mark_abandoned_jobs_dead(&self, kinds: &[String]) -> Result<(), sqlx::Error> {
        loop {
            let mut tx = self.pool.begin().await?;
            let row = sqlx::query(
                "WITH abandoned AS (
                    SELECT id FROM rachis_jobs
                    WHERE status = 'running' AND claimed_until < now() AND attempts >= max_attempts AND kind = ANY($1)
                    ORDER BY claimed_until
                    LIMIT 1
                    FOR UPDATE SKIP LOCKED
                 )
                 UPDATE rachis_jobs j
                 SET status = 'dead', finished_at = now(), claim_token = NULL, claimed_until = NULL, last_error = $2
                 FROM abandoned WHERE j.id = abandoned.id
                 RETURNING j.id, j.kind, j.payload, j.attempts, j.max_attempts",
            )
            .bind(kinds)
            .bind(ABANDONED_ERROR)
            .fetch_optional(&mut *tx)
            .await?;
            let Some(row) = row else {
                return Ok(());
            };
            let job = job_from_row(&row)?;
            tracing::error!(job_id = %job.id, kind = job.kind, attempt = job.attempt, "Job was abandoned on its last attempt");
            self.report_dead_job(&mut tx, &job, ABANDONED_ERROR).await?;
            tx.commit().await?;
        }
    }

    // The savepoint keeps a failing handler from undoing the `dead` mark, which would run the job again.
    async fn report_dead_job(&self, conn: &mut PgConnection, job: &Job, last_error: &str) -> Result<(), sqlx::Error> {
        let Some(handler) = &self.dead_job_handler else {
            return Ok(());
        };
        let mut savepoint = conn.begin().await?;
        match handler.job_died(&mut savepoint, job, last_error).await {
            Ok(()) => savepoint.commit().await?,
            Err(err) => {
                tracing::error!(error = %err, job_id = %job.id, kind = job.kind, "The dead job handler failed");
                savepoint.rollback().await?;
            }
        }
        return Ok(());
    }
}

// === Helpers

fn job_from_row(row: &PgRow) -> Result<Job, sqlx::Error> {
    return Ok(Job {
        id: row.try_get("id")?,
        kind: row.try_get("kind")?,
        payload: row.try_get("payload")?,
        attempt: row.try_get::<i32, _>("attempts")?.unsigned_abs(),
        max_attempts: row.try_get::<i32, _>("max_attempts")?.unsigned_abs(),
    });
}

// Doubles per attempt, then lands between half and all of that, so jobs that failed together do not return together.
fn retry_delay(config: &WorkerConfig, attempt: u32, jitter: f64) -> Duration {
    let doubled = config.first_retry.saturating_mul(2u32.saturating_pow(attempt.saturating_sub(1)));
    return doubled.min(config.longest_retry).mul_f64(0.5 + jitter.clamp(0.0, 1.0) / 2.0);
}

// Postgres text cannot hold a NUL.
fn storable(message: &str) -> String {
    return message.chars().filter(|c| *c != '\0').take(MAX_STORED_ERROR_CHARS).collect();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_double_up_to_the_longest() {
        let config = WorkerConfig::default();
        assert_eq!(retry_delay(&config, 1, 1.0), Duration::from_secs(10));
        assert_eq!(retry_delay(&config, 3, 1.0), Duration::from_secs(40));
        assert_eq!(retry_delay(&config, 3, 0.0), Duration::from_secs(20));
        assert_eq!(retry_delay(&config, 1000, 1.0), Duration::from_secs(3600));
    }

    #[test]
    fn stored_errors_are_capped_and_have_no_nul() {
        assert_eq!(storable("a\0b"), "ab");
        assert_eq!(storable(&"x".repeat(5000)).len(), MAX_STORED_ERROR_CHARS);
    }
}
