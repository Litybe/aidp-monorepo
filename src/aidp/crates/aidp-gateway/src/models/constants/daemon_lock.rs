/// Lock file a daemon holds in its state directory while it runs.
pub const DAEMON_LOCK_FILE: &str = "daemon.lock";
/// Start of the refusal when a daemon holds the lock.
pub const DAEMON_RUNNING: &str = "a daemon is running against this state directory: stop it first";
