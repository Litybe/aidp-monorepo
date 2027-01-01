//! Arguments and messages for the `graphify` knowledge-graph build.

pub const OUTPUT_FLAG: &str = "--output";
pub const CODE_ONLY_FLAG: &str = "--code-only";
pub const EXCLUDE_FLAG: &str = "--exclude";
/// File names graphify writes into its output folder.
pub const GRAPH_JSON_FILE: &str = "graph.json";
pub const GRAPH_REPORT_FILE: &str = "GRAPH_REPORT.md";
pub const GRAPH_HTML_FILE: &str = "graph.html";

/// A build still running after this is stopped: the graph is optional, `run init` is not.
pub const GRAPHIFY_BUILD_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(600);
