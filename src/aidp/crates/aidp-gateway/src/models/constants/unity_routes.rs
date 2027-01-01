//! Constants for the `/api/unity` status, lock, console and test routes.

use aidp_unity::models::constants::cli_values::{PLATFORM_EDIT_MODE, PLATFORM_PLAY_MODE};

pub const STATUS_SEGMENT: &str = "status";
pub const CONSOLE_SEGMENT: &str = "console";
pub const TESTS_SEGMENT: &str = "tests";
pub const LOCK_SEGMENT: &str = "lock";
pub const RELEASE_SEGMENT: &str = "release";
pub const MODES: [&str; 2] = [PLATFORM_EDIT_MODE, PLATFORM_PLAY_MODE];
pub const TEST_RESULTS_DIR: &str = "test-results";
pub const KEY_FILTER: &str = "filter";
pub const KEY_MODE: &str = "mode";
pub const KEY_ID: &str = "id";
pub const KEY_PENDING: &str = "pending";
pub const KEY_RESULT: &str = "result";
