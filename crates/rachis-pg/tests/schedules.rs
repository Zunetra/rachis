//! Repeating jobs against a real Postgres. Run with `TEST_DATABASE_URL` set and `--include-ignored`.

mod common;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::fresh_database;
use rachis_pg::{
    JOBS_SQL, Job, JobError, JobHandler, SCHEDULES_SQL, Schedule, ScheduledRun, Weekday, Worker, WorkerConfig,
};
use sqlx::PgPool;

const KIND: &str = "summary";
const HOUR: Duration = Duration::from_secs(3600);

struct Record(Arc<Mutex<Vec<i64>>>);

#[async_trait::async_trait]
impl JobHandler for Record {
    async fn run(&self, job: &Job) -> Result<(), JobError> {
        self.0.lock().unwrap().push(job.parse::<ScheduledRun>()?.scheduled_for);
        return Ok(());
    }
}

async fn database() -> PgPool {
    return fresh_database(&format!("{}\n{}", JOBS_SQL, SCHEDULES_SQL)).await;
}

fn worker(pool: &PgPool, schedule: Schedule, ran: &Arc<Mutex<Vec<i64>>>) -> Worker {
    return Worker::new(pool.clone(), WorkerConfig::default())
        .handle(KIND, Record(ran.clone()))
        .schedule(KIND, schedule);
}

async fn next_run(pool: &PgPool) -> i64 {
    return sqlx::query_scalar("SELECT extract(epoch FROM next_run_at)::bigint FROM rachis_schedules WHERE kind = $1")
        .bind(KIND)
        .fetch_one(pool)
        .await
        .unwrap();
}

async fn make_due(pool: &PgPool, ago: &str) {
    sqlx::query("UPDATE rachis_schedules SET next_run_at = now() - $1::text::interval")
        .bind(ago)
        .execute(pool)
        .await
        .unwrap();
}

#[tokio::test]
#[ignore = "needs TEST_DATABASE_URL"]
async fn a_new_schedule_waits_for_its_first_run() {
    let pool = database().await;
    let ran = Arc::default();
    assert_eq!(worker(&pool, Schedule::every(HOUR), &ran).run_once().await.unwrap(), 0);
    assert!(ran.lock().unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs TEST_DATABASE_URL"]
async fn several_workers_run_a_due_schedule_once() {
    let pool = database().await;
    let ran = Arc::default();
    worker(&pool, Schedule::every(HOUR), &ran).run_once().await.unwrap();
    make_due(&pool, "1 minute").await;
    let due = next_run(&pool).await;

    let mut workers = Vec::new();
    for _ in 0..4 {
        let worker = worker(&pool, Schedule::every(HOUR), &ran);
        workers.push(tokio::spawn(async move {
            for _ in 0..3 {
                worker.run_once().await.unwrap();
            }
        }));
    }
    for worker in workers {
        worker.await.unwrap();
    }
    let ran = ran.lock().unwrap().clone();
    assert_eq!(ran.len(), 1);
    assert!((ran[0] - due).abs() <= 1, "ran for {}, was due at {}", ran[0], due);
}

#[tokio::test]
#[ignore = "needs TEST_DATABASE_URL"]
async fn missed_runs_become_one_and_the_rhythm_is_kept() {
    let pool = database().await;
    let ran = Arc::default();
    let worker = worker(&pool, Schedule::every(HOUR), &ran);
    worker.run_once().await.unwrap();
    make_due(&pool, "150 minutes").await;
    let missed = next_run(&pool).await;

    worker.run_once().await.unwrap();
    worker.run_once().await.unwrap();
    assert_eq!(ran.lock().unwrap().len(), 1);
    assert!((next_run(&pool).await - missed - 3 * 3600).abs() <= 1);
}

#[tokio::test]
#[ignore = "needs TEST_DATABASE_URL"]
async fn a_restart_keeps_the_next_run_and_a_changed_schedule_moves_it() {
    let pool = database().await;
    let ran = Arc::default();
    worker(&pool, Schedule::every(HOUR), &ran).run_once().await.unwrap();
    sqlx::query("UPDATE rachis_schedules SET next_run_at = now() + interval '5 minutes'").execute(&pool).await.unwrap();
    let first = next_run(&pool).await;

    worker(&pool, Schedule::every(HOUR), &ran).run_once().await.unwrap();
    assert_eq!(next_run(&pool).await, first);
    worker(&pool, Schedule::every(2 * HOUR), &ran).run_once().await.unwrap();
    assert!(next_run(&pool).await > first + 3600);
}

#[tokio::test]
#[ignore = "needs TEST_DATABASE_URL"]
async fn local_times_land_on_the_right_hour_and_day() {
    let pool = database().await;
    let ran = Arc::default();
    for (schedule, weekday) in [
        (Schedule::daily(20, 30, "Africa/Lagos").unwrap(), None),
        (Schedule::weekly(Weekday::Sunday, 20, 30, "Africa/Lagos").unwrap(), Some(7)),
        (Schedule::weekly(Weekday::Monday, 20, 30, "Africa/Lagos").unwrap(), Some(1)),
    ] {
        worker(&pool, schedule, &ran).run_once().await.unwrap();
        let (time, day, ahead): (String, i32, bool) = sqlx::query_as(
            "SELECT to_char(next_run_at AT TIME ZONE 'Africa/Lagos', 'HH24:MI:SS'),
                    extract(isodow FROM next_run_at AT TIME ZONE 'Africa/Lagos')::int,
                    next_run_at > now() AND next_run_at <= now() + interval '7 days'
             FROM rachis_schedules",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(time, "20:30:00");
        assert!(ahead);
        assert!(weekday.is_none_or(|expected| expected == day), "wanted {:?}, got {}", weekday, day);
    }
}

#[tokio::test]
#[ignore = "needs TEST_DATABASE_URL"]
async fn an_unknown_time_zone_does_not_stop_the_other_schedules() {
    let pool = database().await;
    let ran = Arc::default();
    let worker =
        worker(&pool, Schedule::every(HOUR), &ran).schedule("broken", Schedule::daily(8, 0, "Nowhere/Land").unwrap());
    worker.run_once().await.unwrap();
    make_due(&pool, "1 minute").await;
    worker.run_once().await.unwrap();
    assert_eq!(ran.lock().unwrap().len(), 1);
}
