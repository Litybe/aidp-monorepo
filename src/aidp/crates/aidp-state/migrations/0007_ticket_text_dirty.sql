CREATE TABLE ticket_text_dirty (
    key TEXT PRIMARY KEY,
    queued_at_ms INTEGER NOT NULL
);

CREATE TRIGGER tickets_text_inserted AFTER INSERT ON tickets
BEGIN
    INSERT INTO ticket_text_dirty (key, queued_at_ms)
    VALUES (new.key, CAST(strftime('%s', 'now') AS INTEGER) * 1000 + CAST(substr(strftime('%f', 'now'), 4) AS INTEGER))
    ON CONFLICT (key) DO UPDATE SET queued_at_ms = excluded.queued_at_ms;
END;

CREATE TRIGGER tickets_text_changed AFTER UPDATE OF summary, body ON tickets
WHEN old.summary IS NOT new.summary OR old.body IS NOT new.body
BEGIN
    INSERT INTO ticket_text_dirty (key, queued_at_ms)
    VALUES (new.key, CAST(strftime('%s', 'now') AS INTEGER) * 1000 + CAST(substr(strftime('%f', 'now'), 4) AS INTEGER))
    ON CONFLICT (key) DO UPDATE SET queued_at_ms = excluded.queued_at_ms;
END;
