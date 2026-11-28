CREATE TABLE session_queue (
    session INTEGER PRIMARY KEY,
    priority INTEGER NOT NULL,
    queued_at_ms INTEGER NOT NULL,
    workspace_key TEXT,
    reason INTEGER,
    request TEXT NOT NULL
);
