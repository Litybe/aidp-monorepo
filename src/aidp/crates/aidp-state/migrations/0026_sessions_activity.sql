ALTER TABLE sessions ADD COLUMN activity_at TEXT GENERATED ALWAYS AS (
    COALESCE(CASE WHEN json_valid(data) THEN json_extract(data, '$.lastActivityAt') END, ended_at, started_at)
) VIRTUAL;
CREATE INDEX sessions_activity ON sessions (origin_kind, activity_at DESC);
