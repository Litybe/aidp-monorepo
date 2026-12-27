/// Depth of a traversal when the caller has no preference.
pub const DEFAULT_DEPTH: usize = 2;
/// Deepest traversal served.
pub const MAX_DEPTH: usize = 5;
/// Nodes returned when the caller has no preference.
pub const DEFAULT_LIMIT: usize = 40;
/// Most nodes served by one query.
pub const MAX_LIMIT: usize = 200;
/// Most nodes explored while looking for a path.
pub const MAX_PATH_VISITS: usize = 5000;
/// Largest SCIP index read into memory.
pub const MAX_SCIP_FILE_BYTES: u64 = 256 * 1024 * 1024;
/// `source_kind` of a graph read from a SCIP index.
pub const SCIP_SOURCE_KIND: &str = "scip";
/// `source_kind` of a graph read from graphify.
pub const GRAPHIFY_SOURCE_KIND: &str = "graphify";
/// SCIP index files looked up under a project, the first found wins.
pub const SCIP_CANDIDATES: &[&str] = &["index.scip", ".aidp/index.scip"];
/// `source` of the `files` row tracking the imported graph file.
pub const GRAPH_FILES_SOURCE: &str = "code_graph";
/// Node kind of a graphify symbol.
pub const UNKNOWN_KIND: &str = "symbol";
