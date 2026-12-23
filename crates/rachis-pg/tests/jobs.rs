//! Jobs against a real Postgres. Run with `TEST_DATABASE_URL` set and `--include-ignored`.

mod common;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::fresh_database;
use rachis_pg::{
    DeadJobHandler, JOBS_SQL, Job, JobError, JobHandler, JobOptions, Worker, WorkerConfig, enqueue, purge_done_jobs,
};
use sqlx::{PgConnection, PgPool};
use tokio::sync::{Notify, oneshot};
use uuid::Uuid;

const KIND: &str = "scan";

fn config() -> WorkerConfig {
    return WorkerConfig {
        concurrency: 4,
        poll_interval: Duration::from_millis(20),
        lease: Duration::from_secs(30),
        first_retry: Duration::ZERO,
        longest_retry: Duration::ZERO,
    };
}

async fn add(pool: &PgPool, payload: u32, options: JobOptions) -> Option<Uuid> {
    let mut conn = pool.acquire().await.unwrap();
    return enqueue(&mut conn, KIND, &payload, options).await.unwrap();
}

async fn state(pool: &PgPool, id: Uuid) -> (String, i32, Option<String>) {
    return sqlx::query_as("SELECT status, attempts, last_error FROM rachis_jobs WHERE id = $1")
        .bind(id)
        .fetch_one(pool)
        .await
        .unwrap();
}

async fn count(pool: &PgPool) -> i64 {
    return sqlx::query_scalar("SELECT count(*) FROM rachis_jobs").fetch_one(pool).await.unwrap();
}

// === Handlers

struct Record(Arc<Mutex<Vec<u32>>>);

#[async_trait::async_trait]
impl JobHandler for Record {
    async fn run(&self, job: &Job) -> Result<(), JobError> {
        let payload = job.parse::<u32>()?;
        tokio::time::sleep(Duration::from_millis(5)).await;
        self.0.lock().unwrap().push(payload);
        return Ok(());
    }
}

struct Fail(JobError);

#[async_trait::async_trait]
impl JobHandler for Fail {
    async fn run(&self, _job: &Job) -> Result<(), JobError> {
        return Err(self.0.clone());
    }
}

struct Panic;

#[async_trait::async_trait]
impl JobHandler for Panic {
    async fn run(&self, _job: &Job) -> Result<(), JobError> {
        panic!("handler bug");
    }
}

struct Slow {
    started: Arc<Notify>,
    finished: Arc<AtomicUsize>,
    takes: Duration,
}

#[async_trait::async_trait]
impl JobHandler for Slow {
    async fn run(&self, _job: &Job) -> Result<(), JobError> {
        self.started.notify_one();
        tokio::time::sleep(self.takes).await;
        self.finished.fetch_add(1, Ordering::SeqCst);
        return Ok(());
    }
}

fn slow(takes: Duration) -> (Slow, Arc<Notify>, Arc<AtomicUsize>) {
    let started = Arc::new(Notify::new());
    let finished = Arc::new(AtomicUsize::new(0));
    return (Slow { started: started.clone(), finished: finished.clone(), takes }, started, finished);
}

// === Dead job handlers

const ISSUES_SQL: &str = "CREATE TABLE issues (job_id UUID NOT NULL, last_error TEXT NOT NULL)";

struct RaiseIssue {
    then_fail: bool,
}

#[async_trait::async_trait]
impl DeadJobHandler for RaiseIssue {
    async fn job_died(
        &self,
        conn: &mut PgConnection,
        job: &Job,
        last_error: &str,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        sqlx::query("INSERT INTO issues (job_id, last_error) VALUES ($1, $2)")
            .bind(job.id)
            .bind(last_error)
            .execute(&mut *conn)
            .await?;
        if self.then_fail {
            sqlx::query("INSERT INTO no_such_table VALUES (1)").execute(&mut *conn).await?;
        }
        return Ok(());
    }
}

async fn issues(pool: &PgPool) -> Vec<(Uuid, String)> {
    return sqlx::query_as("SELECT job_id, last_error FROM issues").fetch_all(pool).await.unwrap();
}

// === Enqueueing

#[tokio::test]
#[ignore = "needs TEST_DATABASE_URL"]
async fn a_rolled_back_change_leaves_no_job() {
    let pool = fresh_database(JOBS_SQL).await;
    let mut tx = pool.begin().await.unwrap();
    enqueue(&mut tx, KIND, &1, JobOptions::default()).await.unwrap().unwrap();
    tx.rollback().await.unwrap();
    assert_eq!(count(&pool).await, 0);
}

#[tokio::test]
#[ignore = "needs TEST_DATABASE_URL"]
async fn a_dedupe_key_allows_one_job_until_it_is_purged() {
    let pool = fresh_database(JOBS_SQL).await;
    let options = || JobOptions { dedupe_key: Some("scan-1".into()), ..JobOptions::default() };
    assert!(add(&pool, 1, options()).await.is_some());
    assert!(add(&pool, 1, options()).await.is_none());

    let worker = Worker::new(pool.clone(), config()).handle(KIND, Record(Arc::default()));
    worker.run_once().await.unwrap();
    assert!(add(&pool, 1, options()).await.is_none());

    let mut conn = pool.acquire().await.unwrap();
    assert_eq!(purge_done_jobs(&mut conn, Duration::from_secs(3600)).await.unwrap(), 0);
    assert_eq!(purge_done_jobs(&mut conn, Duration::ZERO).await.unwrap(), 1);
    assert!(add(&pool, 1, options()).await.is_some());
}

#[tokio::test]
#[ignore = "needs TEST_DATABASE_URL"]
async fn delayed_jobs_and_unknown_kinds_are_left_alone() {
    let pool = fresh_database(JOBS_SQL).await;
    add(&pool, 1, JobOptions { delay: Duration::from_secs(60), ..JobOptions::default() }).await;
    let worker = Worker::new(pool.clone(), config()).handle(KIND, Record(Arc::default()));
    assert_eq!(worker.run_once().await.unwrap(), 0);

    add(&pool, 2, JobOptions::default()).await;
    let other = Worker::new(pool.clone(), config()).handle("other", Record(Arc::default()));
    assert_eq!(other.run_once().await.unwrap(), 0);
}

// === Claims

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs TEST_DATABASE_URL"]
async fn several_workers_run_each_job_once() {
    let pool = fresh_database(JOBS_SQL).await;
    for payload in 0..60 {
        add(&pool, payload, JobOptions::default()).await;
    }
    let ran = Arc::new(Mutex::new(Vec::new()));
    let mut workers = Vec::new();
    for _ in 0..3 {
        let worker = Worker::new(pool.clone(), config()).handle(KIND, Record(ran.clone()));
        workers.push(tokio::spawn(async move { while worker.run_once().await.unwrap() > 0 {} }));
    }
    for worker in workers {
        worker.await.unwrap();
    }
    let mut ran = ran.lock().unwrap().clone();
    ran.sort_unstable();
    assert_eq!(ran, (0..60).collect::<Vec<u32>>());
}

#[tokio::test]
#[ignore = "needs TEST_DATABASE_URL"]
async fn a_dead_workers_job_is_picked_up_until_attempts_run_out() {
    let pool = fresh_database(JOBS_SQL).await;
    let waiting = add(&pool, 1, JobOptions::default()).await.unwrap();
    let spent = add(&pool, 2, JobOptions { max_attempts: 1, ..JobOptions::default() }).await.unwrap();
    sqlx::query("UPDATE rachis_jobs SET status = 'running', attempts = 1, claimed_until = now() - interval '1 second'")
        .execute(&pool)
        .await
        .unwrap();

    let ran = Arc::new(Mutex::new(Vec::new()));
    let worker = Worker::new(pool.clone(), config()).handle(KIND, Record(ran.clone()));
    assert_eq!(worker.run_once().await.unwrap(), 1);
    assert_eq!(*ran.lock().unwrap(), [1]);
    assert_eq!(state(&pool, waiting).await, ("done".to_string(), 2, None));
    assert_eq!(state(&pool, spent).await.0, "dead");
}

#[tokio::test]
#[ignore = "needs TEST_DATABASE_URL"]
async fn a_worker_that_lost_its_claim_cannot_finish_the_job() {
    let pool = fresh_database(JOBS_SQL).await;
    let id = add(&pool, 1, JobOptions::default()).await.unwrap();
    let (handler, started, _) = slow(Duration::from_millis(200));
    let worker = Worker::new(pool.clone(), config()).handle(KIND, handler);
    let running = tokio::spawn(async move { worker.run_once().await.unwrap() });

    started.notified().await;
    sqlx::query("UPDATE rachis_jobs SET claim_token = $1").bind(Uuid::now_v7()).execute(&pool).await.unwrap();
    running.await.unwrap();
    assert_eq!(state(&pool, id).await.0, "running");
}

#[tokio::test]
#[ignore = "needs TEST_DATABASE_URL"]
async fn a_job_longer_than_its_lease_keeps_its_claim() {
    let pool = fresh_database(JOBS_SQL).await;
    let id = add(&pool, 1, JobOptions::default()).await.unwrap();
    let short = WorkerConfig { lease: Duration::from_millis(600), ..config() };
    let (handler, started, finished) = slow(Duration::from_millis(1800));
    let worker = Worker::new(pool.clone(), short).handle(KIND, handler);
    let running = tokio::spawn(async move { worker.run_once().await.unwrap() });

    started.notified().await;
    tokio::time::sleep(Duration::from_millis(1200)).await;
    let other = Worker::new(pool.clone(), config()).handle(KIND, Record(Arc::default()));
    assert_eq!(other.run_once().await.unwrap(), 0);

    running.await.unwrap();
    assert_eq!(finished.load(Ordering::SeqCst), 1);
    assert_eq!(state(&pool, id).await, ("done".to_string(), 1, None));
}

// === Failures

#[tokio::test]
#[ignore = "needs TEST_DATABASE_URL"]
async fn retries_end_in_dead_with_the_last_error() {
    let pool = fresh_database(JOBS_SQL).await;
    let id = add(&pool, 1, JobOptions { max_attempts: 2, ..JobOptions::default() }).await.unwrap();
    let worker = Worker::new(pool.clone(), config()).handle(KIND, Fail(JobError::retry("provider down")));

    worker.run_once().await.unwrap();
    assert_eq!(state(&pool, id).await, ("queued".to_string(), 1, Some("provider down".to_string())));
    worker.run_once().await.unwrap();
    assert_eq!(state(&pool, id).await, ("dead".to_string(), 2, Some("provider down".to_string())));
    assert_eq!(worker.run_once().await.unwrap(), 0);
}

#[tokio::test]
#[ignore = "needs TEST_DATABASE_URL"]
async fn a_fatal_error_gives_up_at_once_and_a_panic_retries() {
    let pool = fresh_database(JOBS_SQL).await;
    let fatal = add(&pool, 1, JobOptions::default()).await.unwrap();
    let worker = Worker::new(pool.clone(), config()).handle(KIND, Fail(JobError::fatal("bad scan")));
    worker.run_once().await.unwrap();
    assert_eq!(state(&pool, fatal).await, ("dead".to_string(), 1, Some("bad scan".to_string())));

    let panicked = add(&pool, 2, JobOptions::default()).await.unwrap();
    Worker::new(pool.clone(), config()).handle(KIND, Panic).run_once().await.unwrap();
    assert_eq!(state(&pool, panicked).await, ("queued".to_string(), 1, Some("the handler panicked".to_string())));
}

#[tokio::test]
#[ignore = "needs TEST_DATABASE_URL"]
async fn a_requested_wait_is_kept_when_it_is_longer() {
    let pool = fresh_database(JOBS_SQL).await;
    let id = add(&pool, 1, JobOptions::default()).await.unwrap();
    let busy = JobError::retry_after("busy", Duration::from_secs(600));
    Worker::new(pool.clone(), config()).handle(KIND, Fail(busy)).run_once().await.unwrap();

    let waits: bool = sqlx::query_scalar(
        "SELECT run_at BETWEEN now() + interval '9 minutes' AND now() + interval '10 minutes' FROM rachis_jobs WHERE id = $1",
    )
    .bind(id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(waits);
}

#[tokio::test]
#[ignore = "needs TEST_DATABASE_URL"]
async fn only_a_dead_job_is_reported_and_only_once() {
    let pool = fresh_database(&format!("{}\n{}", JOBS_SQL, ISSUES_SQL)).await;
    let id = add(&pool, 1, JobOptions { max_attempts: 2, ..JobOptions::default() }).await.unwrap();
    let worker = Worker::new(pool.clone(), config())
        .handle(KIND, Fail(JobError::retry("provider down")))
        .on_dead(RaiseIssue { then_fail: false });

    worker.run_once().await.unwrap();
    assert!(issues(&pool).await.is_empty());
    worker.run_once().await.unwrap();
    worker.run_once().await.unwrap();
    assert_eq!(issues(&pool).await, [(id, "provider down".to_string())]);
}

#[tokio::test]
#[ignore = "needs TEST_DATABASE_URL"]
async fn a_job_whose_worker_died_on_its_last_attempt_is_reported() {
    let pool = fresh_database(&format!("{}\n{}", JOBS_SQL, ISSUES_SQL)).await;
    let id = add(&pool, 1, JobOptions { max_attempts: 1, ..JobOptions::default() }).await.unwrap();
    sqlx::query("UPDATE rachis_jobs SET status = 'running', attempts = 1, claimed_until = now() - interval '1 second'")
        .execute(&pool)
        .await
        .unwrap();

    let worker = Worker::new(pool.clone(), config())
        .handle(KIND, Record(Arc::default()))
        .on_dead(RaiseIssue { then_fail: false });
    assert_eq!(worker.run_once().await.unwrap(), 0);
    assert_eq!(state(&pool, id).await.0, "dead");
    assert_eq!(issues(&pool).await.len(), 1);
}

#[tokio::test]
#[ignore = "needs TEST_DATABASE_URL"]
async fn a_failing_dead_job_handler_saves_nothing_and_the_job_stays_dead() {
    let pool = fresh_database(&format!("{}\n{}", JOBS_SQL, ISSUES_SQL)).await;
    let id = add(&pool, 1, JobOptions::default()).await.unwrap();
    let worker = Worker::new(pool.clone(), config())
        .handle(KIND, Fail(JobError::fatal("bad scan")))
        .on_dead(RaiseIssue { then_fail: true });
    worker.run_once().await.unwrap();
    assert_eq!(state(&pool, id).await, ("dead".to_string(), 1, Some("bad scan".to_string())));
    assert!(issues(&pool).await.is_empty());
}

// === Shutdown

#[tokio::test]
#[ignore = "needs TEST_DATABASE_URL"]
async fn shutdown_finishes_the_running_job_and_claims_no_more() {
    let pool = fresh_database(JOBS_SQL).await;
    let first = add(&pool, 1, JobOptions::default()).await.unwrap();
    let second = add(&pool, 2, JobOptions::default()).await.unwrap();
    let (handler, started, _) = slow(Duration::from_millis(200));
    let one_at_a_time = WorkerConfig { concurrency: 1, ..config() };
    let worker = Worker::new(pool.clone(), one_at_a_time).handle(KIND, handler);
    let (stop, stopped) = oneshot::channel::<()>();
    let running = tokio::spawn(worker.run(async move {
        let _ = stopped.await;
    }));

    started.notified().await;
    stop.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(5), running).await.unwrap().unwrap();
    assert_eq!(state(&pool, first).await.0, "done");
    assert_eq!(state(&pool, second).await.0, "queued");
}
