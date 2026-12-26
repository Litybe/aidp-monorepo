DROP INDEX IF EXISTS sessions_recent;
CREATE INDEX sessions_recent ON sessions (started_at DESC, id DESC);
