CREATE TABLE owned_sessions (
    provider TEXT NOT NULL,
    session_id TEXT NOT NULL,
    cwd TEXT NOT NULL,
    title TEXT NOT NULL,
    started_at_ms INTEGER NOT NULL,
    PRIMARY KEY (provider, session_id)
);
