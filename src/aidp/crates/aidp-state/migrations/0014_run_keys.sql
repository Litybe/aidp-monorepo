CREATE TABLE run_stages_keep AS SELECT * FROM run_stages;

CREATE TABLE runs_new (
    num INTEGER PRIMARY KEY,
    run_id TEXT NOT NULL UNIQUE,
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

INSERT INTO runs_new (num, run_id, pipeline_id, repo, feature, mode, route_input, run_dir, workspace_root, vault_root, status, is_final, workflow_run_id, started_at, started_at_ms, updated_at_ms, ended_at_ms, revision, settled_seen, cost_usd, tokens_billable, data, native, pixellab, pixellab_balance) SELECT rowid, run_id, pipeline_id, repo, feature, mode, route_input, run_dir, workspace_root, vault_root, status, is_final, workflow_run_id, started_at, started_at_ms, updated_at_ms, ended_at_ms, revision, settled_seen, cost_usd, tokens_billable, data, native, pixellab, pixellab_balance FROM runs;
DROP TABLE runs;
ALTER TABLE runs_new RENAME TO runs;

INSERT INTO run_stages SELECT * FROM run_stages_keep;
DROP TABLE run_stages_keep;

CREATE INDEX runs_feature ON runs (feature, started_at_ms DESC);
CREATE INDEX runs_repo ON runs (repo, started_at_ms DESC);
CREATE INDEX runs_open ON runs (status, started_at_ms DESC) WHERE is_final = 0;
CREATE INDEX runs_recent ON runs (started_at_ms DESC);
CREATE INDEX runs_workflow ON runs (workflow_run_id) WHERE workflow_run_id IS NOT NULL;
CREATE INDEX runs_dir ON runs (run_dir);
CREATE INDEX runs_unsettled ON runs (started_at_ms DESC) WHERE native IS NOT NULL AND (is_final = 0 OR settled_seen = 0);

CREATE TRIGGER runs_journal_cleanup AFTER DELETE ON runs BEGIN
    DELETE FROM transitions WHERE kind = 2 AND entity = old.num;
    DELETE FROM transitions WHERE kind = 3 AND entity >= old.num * 1048576 AND entity < (old.num + 1) * 1048576;
END;
