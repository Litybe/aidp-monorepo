ALTER TABLE ticket_imported_notes RENAME TO ticket_imported_notes_by_key;

CREATE TABLE ticket_imported_notes (
    path TEXT PRIMARY KEY,
    key TEXT NOT NULL,
    content_hash TEXT NOT NULL,
    archived INTEGER NOT NULL DEFAULT 0,
    imported_at_ms INTEGER NOT NULL
);

INSERT OR IGNORE INTO ticket_imported_notes (path, key, content_hash, archived, imported_at_ms)
SELECT path, key, content_hash, archived, imported_at_ms FROM ticket_imported_notes_by_key;

DROP TABLE ticket_imported_notes_by_key;

CREATE INDEX ticket_imported_notes_key ON ticket_imported_notes (key);
