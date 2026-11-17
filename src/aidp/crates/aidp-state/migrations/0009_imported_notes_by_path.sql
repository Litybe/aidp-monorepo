DROP TABLE ticket_imported_notes;

CREATE TABLE ticket_imported_notes (
    path TEXT PRIMARY KEY,
    key TEXT NOT NULL,
    content_hash TEXT NOT NULL,
    archived INTEGER NOT NULL DEFAULT 0,
    imported_at_ms INTEGER NOT NULL
);

CREATE INDEX ticket_imported_notes_key ON ticket_imported_notes (key);
