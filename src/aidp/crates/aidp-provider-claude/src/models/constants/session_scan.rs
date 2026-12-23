pub use aidp_util::env::GATEWAY_DIR_ENV;
pub use aidp_util::names::{AIDP_DIR as HOME_AIDP_DIR, GATEWAY_DIR_NAME};

pub const MAX_HEAD_LINE_BYTES: u64 = 1 << 20;
pub const SESSION_CACHE_FILE: &str = "claude-sessions-cache.json";
pub const SESSION_CACHE_TEMP_EXT: &str = "tmp";
