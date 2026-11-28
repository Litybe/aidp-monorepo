CREATE TABLE run_cold (
    run INTEGER PRIMARY KEY,
    request TEXT NOT NULL,
    state TEXT NOT NULL
);

INSERT INTO run_cold (run, request, state)
SELECT num,
    CASE WHEN native IS NOT NULL AND json_valid(native) THEN COALESCE(native -> '$.request', 'null') ELSE 'null' END,
    CASE WHEN json_valid(data) THEN json_object('inputs', data -> '$.inputs', 'plan', data -> '$.plan', 'knowledge_graph', data -> '$.knowledge_graph', 'knowledge_snapshot', data -> '$.knowledge_snapshot', 'init_warnings', data -> '$.init_warnings') ELSE '{}' END
FROM runs WHERE json_valid(data) OR (native IS NOT NULL AND json_valid(native));

UPDATE runs SET
    data = CASE WHEN json_valid(data) THEN json_remove(data, '$.inputs', '$.plan', '$.knowledge_graph', '$.knowledge_snapshot', '$.init_warnings') ELSE data END,
    native = CASE WHEN native IS NOT NULL AND json_valid(native) THEN json_remove(native, '$.request') ELSE native END
WHERE json_valid(data) OR (native IS NOT NULL AND json_valid(native));

CREATE TRIGGER runs_cold_cleanup AFTER DELETE ON runs BEGIN
    DELETE FROM run_cold WHERE run = old.num;
END;
