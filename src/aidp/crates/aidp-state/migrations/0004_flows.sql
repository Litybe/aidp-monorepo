CREATE TABLE flows (
    key TEXT PRIMARY KEY,
    repo TEXT NOT NULL,
    service TEXT,
    flow TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT '',
    current_step TEXT,
    is_active INTEGER NOT NULL DEFAULT 0,
    updated_at TEXT NOT NULL DEFAULT '',
    report_count INTEGER NOT NULL DEFAULT 0,
    state TEXT,
    runtime TEXT NOT NULL DEFAULT '{}'
);

CREATE INDEX flows_active ON flows (updated_at DESC) WHERE is_active = 1;
CREATE INDEX flows_repo ON flows (repo, updated_at DESC);

CREATE TABLE flow_journal (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    key TEXT NOT NULL,
    at TEXT NOT NULL,
    line TEXT NOT NULL,
    actor TEXT,
    entry_id TEXT
);

CREATE INDEX flow_journal_key ON flow_journal (key, seq);
