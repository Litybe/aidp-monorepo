//! Constants for `GET /api/unity/playtest/captures` and `GET /api/unity/playtest/files/*path`.

pub const UNITY_SEGMENT: &str = "unity";
pub const PLAYTEST_SEGMENT: &str = "playtest";
pub const CAPTURES_SEGMENT: &str = "captures";
pub const QUERY_PROJECT: &str = "project";
pub const API_PREFIX: &str = "/api";
pub const FILES_PREFIX: &str = "/unity/playtest/files/";
pub const STATUS_NOT_FOUND: u16 = 404;
pub const NO_FILE: &str = "file not found";
pub const FIELD_ID: &str = "id";
pub const FIELD_PASSED: &str = "passed";
pub const FIELD_FILES: &str = "files";
pub const FIELD_PATH: &str = "path";
pub const FIELD_SIZE: &str = "size";
pub const FIELD_KIND: &str = "kind";
pub const STATUS_OK: u16 = 200;
