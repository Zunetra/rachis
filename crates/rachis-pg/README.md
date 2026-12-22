# rachis-pg

Background jobs and idempotency keys on Postgres, for Rust web backends using sqlx.

## Setup

Copy [`sql/jobs.sql`](sql/jobs.sql) and [`sql/idempotency.sql`](sql/idempotency.sql) into your own migrations. Your app owns the tables, so add the schema or row level security it needs. The worker must be able to see every row.

## Jobs

```rust
// In the transaction that makes the change:
enqueue(&mut tx, "read_scan", &ScanJob { scan_id }, JobOptions::default()).await?;

// Once, at startup. `ReadScan` implements `JobHandler`.
let worker = Worker::new(pool, WorkerConfig::default()).handle("read_scan", ReadScan { .. });
tokio::spawn(worker.run(shutdown_signal()));
```

- A job exists only if the change that caused it was saved.
- **Delivery is at least once.** Every handler must be safe to run twice.
- Failures wait longer each time, then become `dead` with the last error kept.
- A running job renews its claim. If its worker dies, another picks it up within a minute by default.
- On shutdown a worker stops claiming and finishes what it holds. Wait for its task before the process exits.
- Finished jobs stay until `purge_done_jobs` removes them.

## Idempotency keys

```rust
let mut tx = pool.begin().await?;
if let Idempotency::Replay { status, response } = begin_idempotent(&mut tx, &scope, &key, &body).await? {
    return Ok(replay(status, response));
}
// ... make the change ...
finish_idempotent(&mut tx, &scope, &key, 201, &answer).await?;
tx.commit().await?;
```

A second request with the same key waits for the first, then gets the same answer. If the first fails and rolls back, the key is free again.

Feature `axum` (default) makes `IdempotencyKey` an extractor.

## Limits

- Postgres only. SQLite has no `SKIP LOCKED`.
- TLS is up to the app: turn on one of sqlx's `tls-*` features there.

## Tests

They need a throwaway database, so they are ignored by default:

```sh
docker run --rm -d --name rachis-test-db -e POSTGRES_PASSWORD=rachis -p 5499:5432 postgres:17-alpine
until docker exec rachis-test-db pg_isready -h 127.0.0.1 -U postgres; do sleep 1; done
TEST_DATABASE_URL=postgres://postgres:rachis@localhost:5499/postgres \
  cargo test --workspace --all-features -- --include-ignored
docker stop rachis-test-db
```

See the [repository README](https://github.com/Zunetra/rachis#readme) for the full picture. Licensed under [MIT](https://github.com/Zunetra/rachis/blob/main/LICENSE).
