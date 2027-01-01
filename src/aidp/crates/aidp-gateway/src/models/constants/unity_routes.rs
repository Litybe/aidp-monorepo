//! Constants for the `/api/unity` status, lock, console and test routes.

use aidp_unity::models::constants::cli_values::{PLATFORM_EDIT_MODE, PLATFORM_PLAY_MODE};

pub const STATUS_SEGMENT: &str = "status";
pub const TESTS_SEGMENT: &str = "tests";
pub const MODES: [&str; 2] = [PLATFORM_EDIT_MODE, PLATFORM_PLAY_MODE];
pub const TEST_RESULTS_DIR: &str = "test-results";
pub const KEY_FILTER: &str = "filter";
pub const KEY_ID: &str = "id";
pub const KEY_PENDING: &str = "pending";
