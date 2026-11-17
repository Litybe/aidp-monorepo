CREATE TABLE sessions (
    id TEXT PRIMARY KEY,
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
    data TEXT NOT NULL
);

CREATE INDEX sessions_recent ON sessions (started_at DESC);
CREATE INDEX sessions_status ON sessions (status, started_at DESC);
CREATE INDEX sessions_project ON sessions (project_id, started_at DESC);
CREATE INDEX sessions_ticket ON sessions (ticket_key, started_at DESC) WHERE ticket_key IS NOT NULL;
CREATE INDEX sessions_open ON sessions (started_at DESC) WHERE is_final = 0;
CREATE INDEX sessions_workspace ON sessions (workspace_key) WHERE archived = 0;
