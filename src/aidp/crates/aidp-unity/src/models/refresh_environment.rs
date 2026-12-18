use crate::status::ProcessSource;
use std::time::Duration;

/// The wall clock and the editor processes the compile gate depends on; tests script both.
pub struct RefreshEnvironment<'a> {
    pub processes: &'a dyn ProcessSource,
    pub timeout: Duration,
    pub poll: Duration,
    /// Times the heartbeat tolerance is stretched: 1 by default, more when a longer wait was granted.
    pub wait_multiplier: i64,
    /// Brings the editor to the foreground before the request.
    pub focus: bool,
}
