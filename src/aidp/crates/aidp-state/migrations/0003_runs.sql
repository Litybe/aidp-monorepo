CREATE TABLE runs (
    run_id TEXT PRIMARY KEY,
    pipeline_id TEXT NOT NULL,
    repo TEXT,
    feature TEXT,
    mode TEXT,
    route_input TEXT,
    run_dir TEXT NOT NULL,
    workspace_root TEXT NOT NULL,
    vault_root TEXT,
    status TEXT NOT NULL,
    is_final INTEGER NOT NULL DEFAULT 0,
    workflow_run_id TEXT,
    started_at TEXT NOT NULL,
    started_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL,
    ended_at_ms INTEGER,
    revision INTEGER NOT NULL DEFAULT 1,
    settled_seen INTEGER NOT NULL DEFAULT 0,
    cost_usd REAL,
    tokens_billable INTEGER,
    data TEXT NOT NULL,
    native TEXT,
    pixellab TEXT,
    pixellab_balance TEXT
);

CREATE INDEX runs_feature ON runs (feature, started_at_ms DESC);
CREATE INDEX runs_repo ON runs (repo, started_at_ms DESC);
CREATE INDEX runs_open ON runs (status, started_at_ms DESC) WHERE is_final = 0;
CREATE INDEX runs_recent ON runs (started_at_ms DESC);
CREATE INDEX runs_workflow ON runs (workflow_run_id) WHERE workflow_run_id IS NOT NULL;
CREATE INDEX runs_dir ON runs (run_dir);
CREATE INDEX runs_unsettled ON runs (started_at_ms DESC) WHERE native IS NOT NULL AND (is_final = 0 OR settled_seen = 0);

CREATE TABLE run_stages (
    run_id TEXT NOT NULL REFERENCES runs (run_id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    stage TEXT NOT NULL,
    status TEXT NOT NULL,
    started_at TEXT,
    finished_at TEXT,
    duration_ms INTEGER,
    tokens_used INTEGER,
    model TEXT,
    agent_type TEXT,
    bucket TEXT,
    source TEXT,
    input_tokens INTEGER NOT NULL DEFAULT 0,
    output_tokens INTEGER NOT NULL DEFAULT 0,
    cache_creation_tokens INTEGER NOT NULL DEFAULT 0,
    cache_read_tokens INTEGER NOT NULL DEFAULT 0,
    cost_usd REAL,
    pricing_version TEXT,
    tool_calls INTEGER,
    PRIMARY KEY (run_id, stage)
);

CREATE INDEX run_stages_model ON run_stages (model);
CREATE INDEX run_stages_order ON run_stages (run_id, position);
