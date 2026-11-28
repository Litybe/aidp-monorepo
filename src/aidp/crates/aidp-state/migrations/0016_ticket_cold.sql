CREATE TABLE tickets_new (
    num INTEGER PRIMARY KEY,
    key TEXT NOT NULL UNIQUE,
    key_prefix TEXT,
    key_number INTEGER,
    service TEXT NOT NULL,
    status TEXT NOT NULL,
    source TEXT NOT NULL,
    issue_type TEXT NOT NULL,
    priority_rank INTEGER NOT NULL,
    archived INTEGER NOT NULL DEFAULT 0,
    summary TEXT NOT NULL,
    data TEXT NOT NULL,
    github_repo TEXT,
    github_number INTEGER,
    blocked_reason TEXT,
    run_id TEXT,
    session_id TEXT,
    pr_number INTEGER,
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL,
    revision INTEGER NOT NULL DEFAULT 1
);

INSERT INTO tickets_new (num, key, key_prefix, key_number, service, status, source, issue_type, priority_rank, archived, summary, data, github_repo, github_number, blocked_reason, run_id, session_id, pr_number, created_at_ms, updated_at_ms, revision) SELECT rowid, key, key_prefix, key_number, service, status, source, issue_type, priority_rank, archived, summary, data, github_repo, github_number, blocked_reason, run_id, session_id, pr_number, created_at_ms, updated_at_ms, revision FROM tickets;

CREATE TABLE ticket_cold (
    ticket INTEGER PRIMARY KEY,
    body TEXT NOT NULL,
    extra TEXT NOT NULL DEFAULT ''
);

INSERT INTO ticket_cold (ticket, body, extra) SELECT rowid, body, extra FROM tickets;

DROP TABLE tickets;
ALTER TABLE tickets_new RENAME TO tickets;

CREATE INDEX tickets_status_archived ON tickets (status, archived);
CREATE INDEX tickets_service_archived ON tickets (service, archived);
CREATE INDEX tickets_source_archived ON tickets (source, archived);
CREATE INDEX tickets_github ON tickets (github_repo, github_number);
CREATE INDEX tickets_key_number ON tickets (key_prefix, key_number);
CREATE INDEX tickets_run ON tickets (run_id) WHERE run_id IS NOT NULL;
CREATE INDEX tickets_session ON tickets (session_id) WHERE session_id IS NOT NULL;
CREATE INDEX tickets_source_updated ON tickets (source, updated_at_ms);

CREATE TRIGGER tickets_text_inserted AFTER INSERT ON tickets
BEGIN
    INSERT INTO ticket_text_dirty (key, queued_at_ms)
    VALUES (new.key, CAST(strftime('%s', 'now') AS INTEGER) * 1000 + CAST(substr(strftime('%f', 'now'), 4) AS INTEGER))
    ON CONFLICT (key) DO UPDATE SET queued_at_ms = excluded.queued_at_ms;
END;

CREATE TRIGGER tickets_text_changed AFTER UPDATE OF summary ON tickets
WHEN old.summary IS NOT new.summary
BEGIN
    INSERT INTO ticket_text_dirty (key, queued_at_ms)
    VALUES (new.key, CAST(strftime('%s', 'now') AS INTEGER) * 1000 + CAST(substr(strftime('%f', 'now'), 4) AS INTEGER))
    ON CONFLICT (key) DO UPDATE SET queued_at_ms = excluded.queued_at_ms;
END;

CREATE TRIGGER ticket_cold_text_changed AFTER UPDATE OF body ON ticket_cold
WHEN old.body IS NOT new.body
BEGIN
    INSERT INTO ticket_text_dirty (key, queued_at_ms)
    SELECT key, CAST(strftime('%s', 'now') AS INTEGER) * 1000 + CAST(substr(strftime('%f', 'now'), 4) AS INTEGER) FROM tickets WHERE num = new.ticket
    ON CONFLICT (key) DO UPDATE SET queued_at_ms = excluded.queued_at_ms;
END;

CREATE TRIGGER tickets_cold_cleanup AFTER DELETE ON tickets
BEGIN
    DELETE FROM ticket_cold WHERE ticket = old.num;
END;
