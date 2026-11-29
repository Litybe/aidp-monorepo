CREATE TABLE flows_new (
    num INTEGER PRIMARY KEY,
    key TEXT NOT NULL UNIQUE,
    repo TEXT NOT NULL,
    service TEXT,
    flow TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT '',
    current_step TEXT,
    is_active INTEGER NOT NULL DEFAULT 0,
    updated_at TEXT NOT NULL DEFAULT '',
    report_count INTEGER NOT NULL DEFAULT 0,
    state TEXT,
    runtime TEXT NOT NULL DEFAULT '{}',
    detail_purged INTEGER NOT NULL DEFAULT 0
);

INSERT INTO flows_new (num, key, repo, service, flow, status, current_step, is_active, updated_at, report_count, state, runtime) SELECT rowid, key, repo, service, flow, status, current_step, is_active, updated_at, report_count, state, runtime FROM flows;
DROP TABLE flows;
ALTER TABLE flows_new RENAME TO flows;

CREATE INDEX flows_active ON flows (updated_at DESC) WHERE is_active = 1;
CREATE INDEX flows_repo ON flows (repo, updated_at DESC);
CREATE INDEX flows_purgeable ON flows (updated_at) WHERE is_active = 0 AND detail_purged = 0;

CREATE TABLE flow_cold (
    flow INTEGER PRIMARY KEY,
    def TEXT,
    ticket TEXT NOT NULL
);

INSERT INTO flow_cold (flow, def, ticket)
SELECT num, NULLIF(state -> '$.def', 'null'), COALESCE(state -> '$.ticket', 'null')
FROM flows WHERE json_valid(state);

UPDATE flows SET state = json_remove(state, '$.def', '$.ticket') WHERE json_valid(state);
