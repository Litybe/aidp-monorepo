//! Path segments, query keys and media types that several route modules of the daemon share.

pub const UNITY_SEGMENT: &str = "unity";
pub const MEMORY_SEGMENT: &str = "memory";
pub const QUERY_PATH: &str = "path";
pub const QUERY_PROJECT_ID: &str = "projectId";
pub const QUERY_REFRESH: &str = "refresh";
pub const QUERY_REPO: &str = "repo";
/// The text searched for.
pub const QUERY_TEXT: &str = "q";

pub const MIME_MARKDOWN: &str = "text/markdown; charset=utf-8";
pub const MIME_PLAIN: &str = "text/plain; charset=utf-8";
