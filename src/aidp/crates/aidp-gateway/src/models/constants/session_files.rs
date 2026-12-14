//! Bounded listing of relative file paths in a session workspace.

pub const DEFAULT_FILE_LIMIT: usize = 50;
pub const MAX_FILE_LIMIT: usize = 100;
pub const MAX_WALK_DEPTH: usize = 10;
pub const MAX_WALK_VISITED: usize = 5000;
pub const QUERY_FILTER: &str = "q";
pub const QUERY_LIMIT: &str = "limit";
pub const SKIPPED_DIRS: &[&str] = &[
    ".git",
    "node_modules",
    "target",
    "Library",
    "Temp",
    "Logs",
    "obj",
    "Build",
    "Builds",
    ".vs",
    ".idea",
    "dist",
    "dist-desk",
];
