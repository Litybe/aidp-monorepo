//! Messages of `gh pr checks` and of the wait on them.

use std::time::Duration;

pub const NO_CHECKS_REPORTED: &str = "no checks reported";
pub const CONCLUSION_FAILURE: &str = "failure";
pub const CONCLUSION_PENDING: &str = "pending";
pub const CONCLUSION_SUCCESS: &str = "success";
pub const CONCLUSION_NONE: &str = "none";
/// How long a wait accepts that GitHub has not registered any check yet.
pub const NO_CHECKS_GRACE: Duration = Duration::from_secs(60);
pub const WATCH_TIMEOUT: &str = "checks still pending after the allowed time";
