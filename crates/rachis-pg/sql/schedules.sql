-- Repeating jobs for rachis-pg. Copy into one of your own migrations, next to jobs.sql.
CREATE TABLE rachis_schedules (
    kind TEXT PRIMARY KEY,
    cadence TEXT NOT NULL,
    next_run_at TIMESTAMPTZ NOT NULL
);
