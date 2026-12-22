-- Background jobs for rachis-pg. Copy into one of your own migrations.
CREATE TABLE rachis_jobs (
    id UUID PRIMARY KEY,
    kind TEXT NOT NULL,
    payload JSONB NOT NULL,
    status TEXT NOT NULL DEFAULT 'queued' CHECK (status IN ('queued', 'running', 'done', 'dead')),
    dedupe_key TEXT,
    attempts INTEGER NOT NULL DEFAULT 0,
    max_attempts INTEGER NOT NULL CHECK (max_attempts > 0),
    run_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    claim_token UUID,
    claimed_until TIMESTAMPTZ,
    last_error TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    finished_at TIMESTAMPTZ
);

CREATE UNIQUE INDEX rachis_jobs_dedupe ON rachis_jobs (kind, dedupe_key) WHERE dedupe_key IS NOT NULL;
CREATE INDEX rachis_jobs_due ON rachis_jobs (run_at) WHERE status IN ('queued', 'running');
