DROP INDEX ticket_events_key;

CREATE INDEX tickets_live_bugs ON tickets (key) WHERE issue_type = 'Bug' AND archived = 0;
CREATE INDEX tickets_pr ON tickets (pr_number, service COLLATE NOCASE) WHERE pr_number IS NOT NULL AND archived = 0;
