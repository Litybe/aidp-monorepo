//! File bridge of the playtest package: where requests go and results come back.

pub const TEST_RESULTS_DIR: [&str; 2] = [".aidp", "test-results"];
pub const TEST_REQUESTS_DIR: &str = "requests";
pub const JSON_EXTENSION: &str = "json";
pub const TEMP_EXTENSION: &str = "tmp";
pub const TEST_REQUEST_PREFIX: &str = "ut-";
pub const ID_MODE_SEPARATOR: &str = "-";
pub const EMPTY_REQUEST_BODY: &str = "{}";
