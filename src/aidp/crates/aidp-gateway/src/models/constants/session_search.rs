//! Bounds and query parameter names for `GET /api/sessions/search`.

pub const QUERY_TEXT: &str = "q";
pub const QUERY_PROVIDER: &str = "provider";
pub const QUERY_PROJECT: &str = "project";
pub const QUERY_DAYS: &str = "days";
pub const QUERY_ROLE: &str = "role";
pub const QUERY_LIMIT: &str = "limit";
pub const QUERY_OFFSET: &str = "offset";

pub const DEFAULT_LIMIT: usize = 20;
pub const MAX_LIMIT: usize = 50;
pub const MAX_SCAN_SESSIONS: usize = 120;
pub const MAX_SCAN_MS: u64 = 2500;
pub const MAX_QUERY_CHARS: usize = 512;
pub const MAX_EVENTS_PER_SESSION: usize = 5000;
pub const MAX_TEXT_BYTES_PER_SESSION: usize = 2_000_000;
pub const MAX_HITS_PER_SESSION: usize = 5;
pub const MAX_EXCERPT_CHARS: usize = 180;
pub const EXCERPT_LEAD_CHARS: usize = 55;
pub const STATUS_DONE: &str = "done";
