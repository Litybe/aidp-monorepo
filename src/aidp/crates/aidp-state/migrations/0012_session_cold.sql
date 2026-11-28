CREATE TABLE session_cold (
    session INTEGER PRIMARY KEY,
    prompt TEXT NOT NULL,
    inputs TEXT NOT NULL
);

INSERT INTO session_cold (session, prompt, inputs)
SELECT rowid, COALESCE(json_extract(data, '$.prompt'), ''), COALESCE(json_extract(data, '$.inputs'), 'null')
FROM sessions;

UPDATE sessions SET data = json_remove(data, '$.prompt', '$.inputs');
