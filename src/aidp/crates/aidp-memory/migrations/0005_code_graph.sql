CREATE TABLE code_nodes (
    project TEXT NOT NULL,
    id TEXT NOT NULL,
    name TEXT NOT NULL,
    kind TEXT NOT NULL,
    file_path TEXT NOT NULL,
    start_line INTEGER NOT NULL,
    end_line INTEGER NOT NULL,
    signature TEXT NOT NULL DEFAULT '',
    source_kind TEXT NOT NULL,
    PRIMARY KEY (project, id)
);
CREATE INDEX code_nodes_name ON code_nodes (project, name COLLATE NOCASE);
CREATE INDEX code_nodes_file ON code_nodes (project, file_path);

CREATE TABLE code_edges (
    project TEXT NOT NULL,
    source_id TEXT NOT NULL,
    target_id TEXT NOT NULL,
    kind TEXT NOT NULL,
    PRIMARY KEY (project, source_id, target_id, kind)
);
CREATE INDEX code_edges_target ON code_edges (project, target_id, kind);
CREATE INDEX code_edges_source ON code_edges (project, source_id, kind);
