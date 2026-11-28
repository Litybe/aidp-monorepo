ALTER TABLE tickets ADD COLUMN archived_at_ms INTEGER NOT NULL DEFAULT 0;
ALTER TABLE tickets ADD COLUMN detail_purged INTEGER NOT NULL DEFAULT 0;

UPDATE tickets SET archived_at_ms = CAST(strftime('%s', 'now') AS INTEGER) * 1000 + CAST(substr(strftime('%f', 'now'), 4) AS INTEGER) WHERE archived = 1;

CREATE INDEX tickets_purgeable ON tickets (archived_at_ms) WHERE archived = 1 AND detail_purged = 0 AND archived_at_ms > 0 AND status IN ('done', 'cancelled');

CREATE TRIGGER tickets_archived_at_set AFTER UPDATE OF archived ON tickets
WHEN new.archived = 1 AND old.archived = 0
BEGIN
    UPDATE tickets SET archived_at_ms = CAST(strftime('%s', 'now') AS INTEGER) * 1000 + CAST(substr(strftime('%f', 'now'), 4) AS INTEGER) WHERE num = new.num;
END;

CREATE TRIGGER tickets_archived_at_cleared AFTER UPDATE OF archived ON tickets
WHEN new.archived = 0 AND old.archived = 1
BEGIN
    UPDATE tickets SET archived_at_ms = 0 WHERE num = new.num;
END;

CREATE TRIGGER tickets_archived_at_inserted AFTER INSERT ON tickets
WHEN new.archived = 1
BEGIN
    UPDATE tickets SET archived_at_ms = CAST(strftime('%s', 'now') AS INTEGER) * 1000 + CAST(substr(strftime('%f', 'now'), 4) AS INTEGER) WHERE num = new.num;
END;
