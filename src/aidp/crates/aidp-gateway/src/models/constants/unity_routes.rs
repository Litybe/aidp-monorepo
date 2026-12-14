//! Constants for the `/api/unity` status, lock, console and test routes.

use crate::models::enums::ApiStatus;

pub const UNITY_SEGMENT: &str = "unity";
pub const STATUS_SEGMENT: &str = "status";
pub const CONSOLE_SEGMENT: &str = "console";
pub const TESTS_SEGMENT: &str = "tests";
pub const RESULT_SEGMENT: &str = "result";
pub const LOCK_SEGMENT: &str = "lock";
pub const RELEASE_SEGMENT: &str = "release";
pub const QUERY_PROJECT: &str = "project";
pub const BODY_PROJECT: &str = "project";
pub const STATUS_OK: u16 = 200;
pub const STATUS_ACCEPTED: u16 = 202;
pub const STATUS_UNAVAILABLE: u16 = 503;
pub const STATUS_BAD_REQUEST: u16 = ApiStatus::BadRequest.status();
pub const STATUS_NOT_FOUND: u16 = ApiStatus::NotFound.status();
pub const STATUS_CONFLICT: u16 = ApiStatus::Conflict.status();
pub const STATUS_INTERNAL: u16 = ApiStatus::Internal.status();
pub const INTERNAL_ERROR_MESSAGE: &str = "internal error";
pub const MODE_EDIT: &str = "EditMode";
pub const MODE_PLAY: &str = "PlayMode";
pub const MODES: [&str; 2] = [MODE_EDIT, MODE_PLAY];
pub const REQUEST_ID_PREFIX: &str = "ut-";
pub const AIDP_DIR: &str = ".aidp";
pub const TEST_RESULTS_DIR: &str = "test-results";
pub const REQUESTS_DIR: &str = "requests";
pub const TMP_EXTENSION: &str = ".tmp";
pub const FILTER_SEPARATOR: char = ';';
pub const KEY_FILTER: &str = "filter";
pub const KEY_MODE: &str = "mode";
pub const KEY_ID: &str = "id";
pub const KEY_PENDING: &str = "pending";
pub const KEY_RESULT: &str = "result";
