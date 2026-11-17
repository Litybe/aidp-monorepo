CREATE TABLE tickets (
    key TEXT PRIMARY KEY,
    key_prefix TEXT,
    key_number INTEGER,
    service TEXT NOT NULL,
    status TEXT NOT NULL,
    source TEXT NOT NULL,
    issue_type TEXT NOT NULL,
    priority_rank INTEGER NOT NULL,
    archived INTEGER NOT NULL DEFAULT 0,
    summary TEXT NOT NULL,
    body TEXT NOT NULL,
    extra TEXT NOT NULL DEFAULT '',
    data TEXT NOT NULL,
    github_repo TEXT,
    github_number INTEGER,
    blocked_reason TEXT,
    run_id TEXT,
    session_id TEXT,
    pr_number INTEGER,
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
);

CREATE INDEX tickets_status_archived ON tickets (status, archived);
CREATE INDEX tickets_service_archived ON tickets (service, archived);
CREATE INDEX tickets_source_archived ON tickets (source, archived);
CREATE INDEX tickets_github ON tickets (github_repo, github_number);
CREATE INDEX tickets_key_number ON tickets (key_prefix, key_number);
CREATE INDEX tickets_run ON tickets (run_id) WHERE run_id IS NOT NULL;
CREATE INDEX tickets_session ON tickets (session_id) WHERE session_id IS NOT NULL;

CREATE TABLE ticket_events (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    at_ms INTEGER NOT NULL,
    ticket_key TEXT NOT NULL,
    from_status TEXT,
    to_status TEXT NOT NULL,
    actor TEXT NOT NULL,
    reason TEXT,
    session_id TEXT
);

CREATE INDEX ticket_events_key ON ticket_events (ticket_key, id);
CREATE INDEX ticket_events_at ON ticket_events (at_ms);
