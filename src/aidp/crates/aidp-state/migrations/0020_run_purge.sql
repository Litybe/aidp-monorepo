ALTER TABLE runs ADD COLUMN detail_purged INTEGER NOT NULL DEFAULT 0;

CREATE INDEX runs_purgeable ON runs (ended_at_ms) WHERE is_final = 1 AND detail_purged = 0 AND native IS NOT NULL;
