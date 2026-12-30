//! `GET /api/flows/:key/ci-tests` and the event of a written progress file.

use std::time::Duration;

pub const FLOWS_SEGMENT: &str = "flows";
pub const PATH_SEPARATOR: char = '/';
pub const CI_TESTS_SEGMENT: &str = "ci-tests";
pub const CI_TESTS_CHANGED_EVENT: &str = "ci.tests_changed";
/// One event per interval at most, so a long run does not fill the replay ring.
pub const WATCH_INTERVAL: Duration = Duration::from_secs(5);
pub const WATCHER_THREAD: &str = "ci-tests-watcher";
