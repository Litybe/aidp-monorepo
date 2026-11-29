CREATE TABLE sessions_new (
    num INTEGER PRIMARY KEY,
    id TEXT NOT NULL UNIQUE,
    project_id TEXT NOT NULL,
    project_name TEXT NOT NULL,
    status TEXT NOT NULL,
    is_final INTEGER NOT NULL DEFAULT 0,
    started_at TEXT NOT NULL,
    ended_at TEXT,
    archived INTEGER NOT NULL DEFAULT 0,
    template_id TEXT,
    target TEXT,
    title TEXT,
    origin_kind TEXT NOT NULL,
    origin_ref TEXT,
    ticket_key TEXT,
    workspace_key TEXT NOT NULL,
    cost_usd REAL,
    data TEXT NOT NULL,
    detail_purged INTEGER NOT NULL DEFAULT 0
);

INSERT INTO sessions_new (num, id, project_id, project_name, status, is_final, started_at, ended_at, archived, template_id, target, title, origin_kind, origin_ref, ticket_key, workspace_key, cost_usd, data) SELECT rowid, id, project_id, project_name, status, is_final, started_at, ended_at, archived, template_id, target, title, origin_kind, origin_ref, ticket_key, workspace_key, cost_usd, data FROM sessions;
DROP TABLE sessions;
ALTER TABLE sessions_new RENAME TO sessions;

CREATE INDEX sessions_recent ON sessions (started_at DESC);
CREATE INDEX sessions_status ON sessions (status, started_at DESC);
CREATE INDEX sessions_project ON sessions (project_id, started_at DESC);
CREATE INDEX sessions_ticket ON sessions (ticket_key, started_at DESC) WHERE ticket_key IS NOT NULL;
CREATE INDEX sessions_open ON sessions (started_at DESC) WHERE is_final = 0;
CREATE INDEX sessions_workspace ON sessions (workspace_key) WHERE archived = 0;
CREATE INDEX sessions_purgeable ON sessions (ended_at) WHERE is_final = 1 AND detail_purged = 0;

CREATE TABLE transitions (
    kind INTEGER NOT NULL,
    entity INTEGER NOT NULL,
    seq INTEGER NOT NULL,
    event INTEGER NOT NULL,
    to_state INTEGER NOT NULL,
    at_ms INTEGER NOT NULL,
    PRIMARY KEY (kind, entity, seq)
) WITHOUT ROWID;
