-- Idempotency keys for rachis-pg. Copy into one of your own migrations.
CREATE TABLE rachis_idempotency (
    scope TEXT NOT NULL,
    key TEXT NOT NULL,
    request_hash TEXT NOT NULL,
    status_code INTEGER,
    response JSONB,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (scope, key)
);

CREATE INDEX rachis_idempotency_created_at ON rachis_idempotency (created_at);
