//! Arguments and messages for the `graphify` knowledge-graph build.

pub const OUTPUT_FLAG: &str = "--output";
pub const CODE_ONLY_FLAG: &str = "--code-only";
pub const EXCLUDE_FLAG: &str = "--exclude";
pub const GRAPHIFY_NOT_FOUND: &str = "graphify CLI not found on PATH. Install with `pip install graphifyy` or set AIDP_GRAPHIFY_BIN to an explicit path.";

/// A build still running after this is stopped: the graph is optional, `run init` is not.
pub const GRAPHIFY_BUILD_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(600);
