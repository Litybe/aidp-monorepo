use std::time::Duration;

pub const PROCESS_POLL: Duration = Duration::from_millis(25);
pub const EXIT_LIMIT: Duration = Duration::from_secs(5);
pub const JOIN_FAILED: &str = "flow action worker did not join";
