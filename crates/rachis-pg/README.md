# rachis-pg

Background jobs, repeating jobs and idempotency keys on Postgres, for Rust web backends that use sqlx. No extra server to run.

## Feature flags

Nothing is on by default. Jobs work without a framework.

| Feature | What it adds |
| --- | --- |
| `actix` | `IdempotencyKey` as an actix-web handler argument |
| `axum` | `IdempotencyKey` as an axum extractor |

```toml
rachis-pg = { version = "0.5", features = ["actix"] }
```

You also need `sqlx` 0.8 with one of its `tls-*` features if your database uses TLS, and `async-trait` to write job handlers.

## Setup

Copy [`jobs.sql`](https://github.com/Zunetra/rachis/blob/main/crates/rachis-pg/sql/jobs.sql), [`schedules.sql`](https://github.com/Zunetra/rachis/blob/main/crates/rachis-pg/sql/schedules.sql) and [`idempotency.sql`](https://github.com/Zunetra/rachis/blob/main/crates/rachis-pg/sql/idempotency.sql) into your own migrations. They are also in the crate as `JOBS_SQL`, `SCHEDULES_SQL` and `IDEMPOTENCY_SQL`. Leave out `schedules.sql` if nothing repeats.

You own the tables, so add the schema or row level security you use. They are found through the connection's `search_path`, and the worker's role must be able to see every row.

## Jobs

1. **Save a job in the same transaction as your change.** If the change rolls back, the job never existed.
2. **A worker claims it** and runs your handler, outside any transaction.
3. **If it fails, it runs again later.** If it keeps failing, it is marked `dead` with its last error.

```rust,no_run
use rachis_pg::{Job, JobError, JobHandler, JobOptions, Worker, WorkerConfig, enqueue};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;

#[derive(Serialize, Deserialize)]
struct ReadScanJob {
    scan_id: i64,
}

async fn save_scan(pool: &PgPool, scan_id: i64) -> Result<(), Box<dyn std::error::Error>> {
    let mut tx = pool.begin().await?;
    sqlx::query("INSERT INTO scans (id) VALUES ($1)").bind(scan_id).execute(&mut *tx).await?;
    enqueue(&mut tx, "read_scan", &ReadScanJob { scan_id }, JobOptions::default()).await?;
    tx.commit().await?;
    return Ok(());
}

struct ReadScan;

#[async_trait::async_trait]
impl JobHandler for ReadScan {
    async fn run(&self, job: &Job) -> Result<(), JobError> {
        let payload = job.parse::<ReadScanJob>()?;
        if payload.scan_id < 0 {
            return Err(JobError::fatal("no such scan")); // give up at once
        }
        println!("reading scan {}, attempt {}", payload.scan_id, job.attempt);
        return Ok(()); // or JobError::retry("...") to try again later, or retry_after to wait at least a given time
    }
}

async fn run_worker(pool: PgPool, shutdown: impl Future<Output = ()>) {
    Worker::new(pool, WorkerConfig::default()).handle("read_scan", ReadScan).run(shutdown).await;
}
```

**A job can run more than once,** for example when a worker stops after doing the work but before recording it. Every handler must be safe to repeat. `job.id` is the same on every attempt, so you can use it to spot one.

### Job options

| Option | Default | Meaning |
| --- | --- | --- |
| `delay` | None | Wait before the first attempt |
| `max_attempts` | 5 | Attempts before the job is `dead` |
| `dedupe_key` | None | Skip saving when this kind already has a job with the same key. Finished jobs count until they are purged |

### Worker settings

| Setting | Default | Meaning |
| --- | --- | --- |
| `concurrency` | 4 | Jobs run at once |
| `poll_interval` | 2 seconds | How often to look for jobs |
| `lease` | 1 minute | How long before another worker takes over a dead one's job. A running job renews its own |
| `first_retry` | 10 seconds | Wait before the second attempt. It doubles each time |
| `longest_retry` | 1 hour | The longest wait |

### Job states

| State | Meaning |
| --- | --- |
| `queued` | Waiting for its time, or for a retry |
| `running` | Claimed by a worker |
| `done` | Finished. Kept until you call `purge_done_jobs` |
| `dead` | Given up. Kept so someone can read `last_error` |

### Running workers

- Run as many as you like, in one process or several. No two hold the same job.
- On shutdown a worker stops claiming and finishes what it holds. Wait for its task before your process exits.
- A kind with no handler is left for other workers.
- Error messages are stored, so keep secrets out of them.
- `run_once` saves the scheduled jobs that are due and runs one batch, for tests or a cron task.

### Repeating jobs

Give the worker a schedule, and it saves a job of that kind each time it is due. The job then runs, retries and dies like any other.

```rust,no_run
use rachis_pg::{InvalidTime, Job, JobError, JobHandler, Schedule, ScheduledRun, Weekday, Worker, WorkerConfig};
use sqlx::PgPool;

struct SendSummary;

#[async_trait::async_trait]
impl JobHandler for SendSummary {
    async fn run(&self, job: &Job) -> Result<(), JobError> {
        let run = job.parse::<ScheduledRun>()?;
        println!("summary for the run due at {}", run.scheduled_for); // Unix seconds
        return Ok(());
    }
}

fn summary_worker(pool: PgPool) -> Result<Worker, InvalidTime> {
    return Ok(Worker::new(pool, WorkerConfig::default())
        .handle("evening_summary", SendSummary)
        .handle("weekly_summary", SendSummary)
        .schedule("evening_summary", Schedule::daily(20, 0, "Africa/Lagos")?)
        .schedule("weekly_summary", Schedule::weekly(Weekday::Monday, 8, 0, "Africa/Lagos")?));
}
```

`Schedule::every(duration)` repeats at a fixed interval instead.

- **Give every worker the same schedules.** Each run is still saved once.
- **Missed runs become one.** After a day with no worker, an hourly job runs once, then keeps its rhythm.
- **One schedule per kind.** Changing it takes effect when a worker starts with the new one.
- **An unknown time zone never runs.** It is logged as an error, and other schedules carry on.

### When a job is given up

`on_dead` tells your app, so nobody has to go looking for `dead` rows:

```rust
use rachis_pg::{DeadJobHandler, Job};
use sqlx::PgConnection;

struct RaiseIssue;

#[async_trait::async_trait]
impl DeadJobHandler for RaiseIssue {
    async fn job_died(
        &self,
        conn: &mut PgConnection,
        job: &Job,
        last_error: &str,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        sqlx::query("INSERT INTO issues (job_kind, details) VALUES ($1, $2)")
            .bind(&job.kind)
            .bind(last_error)
            .execute(conn)
            .await?;
        return Ok(());
    }
}
```

Add it with `Worker::new(..).on_dead(RaiseIssue)`. What it saves is committed together with the `dead` mark, even when the worker crashed on the last attempt. Only write to the database in it. To send an alert, `enqueue` another job.

## Idempotency keys

A client sends the same `Idempotency-Key` header when it retries. The change happens once, and both requests get the same answer.

### actix-web

```rust
use actix_web::http::StatusCode;
use actix_web::{HttpResponse, web};
use rachis_api::ApiError;
use rachis_pg::{Idempotency, IdempotencyKey, begin_idempotent, finish_idempotent};
use sqlx::PgPool;

async fn create_order(
    pool: web::Data<PgPool>,
    key: IdempotencyKey,
    body: web::Bytes,
) -> Result<HttpResponse, ApiError> {
    let scope = "client-1:create_order"; // who is calling, and what for
    let mut tx = pool.begin().await?;

    if let Idempotency::Replay { status, response } = begin_idempotent(&mut tx, scope, &key, &body).await? {
        let status = StatusCode::from_u16(status).map_err(ApiError::internal)?;
        return Ok(HttpResponse::build(status).json(response));
    }

    let order = serde_json::json!({ "id": 1 }); // make your change here, using `tx`
    finish_idempotent(&mut tx, scope, &key, 201, &order).await?;
    tx.commit().await?;
    return Ok(HttpResponse::Created().json(order));
}
```

### axum

Only the arguments and the response differ:

```rust
use axum::body::Bytes;
use axum::extract::State;
use rachis_api::{ApiEnvelope, ApiError};
use rachis_pg::{IdempotencyKey, begin_idempotent};
use sqlx::PgPool;

async fn create_order(
    State(pool): State<PgPool>,
    key: IdempotencyKey,
    body: Bytes,
) -> Result<ApiEnvelope<()>, ApiError> {
    let mut tx = pool.begin().await?;
    let _outcome = begin_idempotent(&mut tx, "client-1:create_order", &key, &body).await?;
    // Continue exactly as above.
    return Ok(ApiEnvelope::ok("Order created.", ()));
}
```

### What happens

| Situation | Result |
| --- | --- |
| First time | `Fresh`. Do the work, then call `finish_idempotent` |
| Same key and body again | `Replay`, with the stored answer |
| Two at the same moment | The second waits for the first, then gets its answer |
| The first one failed | The rollback frees the key, so a retry goes ahead |
| Same key, different body | 409 `IDEMPOTENCY_CONFLICT` |
| No key | 400 `IDEMPOTENCY_KEY_REQUIRED` |
| After 24 hours | The key can be used again |

- Return an error instead of calling `finish_idempotent` when the request fails.
- Use the default isolation level.
- Run `purge_idempotency_keys` daily.

## Limits

Postgres only. SQLite has no `SKIP LOCKED`, which is what stops two workers from taking the same job.

## Tests

They need a throwaway database, so they are ignored by default. CI runs them on Postgres 17 and 18:

```sh
docker run --rm -d --name rachis-test-db -e POSTGRES_PASSWORD=rachis -p 5499:5432 postgres:17-alpine
until docker exec rachis-test-db pg_isready -h 127.0.0.1 -U postgres; do sleep 1; done
TEST_DATABASE_URL=postgres://postgres:rachis@localhost:5499/postgres \
  cargo test -p rachis-pg --all-features -- --include-ignored
docker stop rachis-test-db
```

Part of [rachis](https://github.com/Zunetra/rachis#readme). Licensed under [MIT](https://github.com/Zunetra/rachis/blob/main/LICENSE).
