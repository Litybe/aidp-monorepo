ALTER TABLE tickets ADD COLUMN revision INTEGER NOT NULL DEFAULT 1;

CREATE TABLE ticket_imported_notes (
    key TEXT PRIMARY KEY,
    path TEXT NOT NULL,
    content_hash TEXT NOT NULL,
    archived INTEGER NOT NULL DEFAULT 0,
    imported_at_ms INTEGER NOT NULL
);

CREATE TABLE legacy_documents (
    kind TEXT NOT NULL,
    key TEXT NOT NULL,
    name TEXT NOT NULL,
    text TEXT NOT NULL,
    imported_at_ms INTEGER NOT NULL,
    PRIMARY KEY (kind, key, name)
);
