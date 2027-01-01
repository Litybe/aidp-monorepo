//! Constants for `GET /api/unity/playtest/captures` and `GET /api/unity/playtest/files/*path`.

pub use crate::models::constants::http_status::{STATUS_NOT_FOUND, STATUS_OK};
pub use crate::models::constants::static_ui::API_PREFIX;

pub const PLAYTEST_SEGMENT: &str = "playtest";
pub const CAPTURES_SEGMENT: &str = "captures";
pub const FILES_PREFIX: &str = "/unity/playtest/files/";
