CREATE TABLE vector_generation (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    value INTEGER NOT NULL
);
INSERT INTO vector_generation (id, value) VALUES (1, 0);
CREATE TRIGGER chunk_vectors_generation_insert AFTER INSERT ON chunk_vectors
BEGIN
    UPDATE vector_generation SET value = value + 1;
END;
CREATE TRIGGER chunk_vectors_generation_update AFTER UPDATE ON chunk_vectors
BEGIN
    UPDATE vector_generation SET value = value + 1;
END;
CREATE TRIGGER chunk_vectors_generation_delete AFTER DELETE ON chunk_vectors
BEGIN
    UPDATE vector_generation SET value = value + 1;
END;
CREATE TRIGGER chunks_generation_scope AFTER UPDATE OF project, source ON chunks
BEGIN
    UPDATE vector_generation SET value = value + 1;
END;
