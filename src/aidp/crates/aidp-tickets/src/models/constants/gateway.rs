//! Defaults of the `gateway:` section of `config.yaml`.

pub const DEFAULT_MAX_LIVE_SESSIONS: usize = 32;
pub const DEFAULT_READ_ONLY_SESSIONS: usize = 3;
pub const DEFAULT_MAX_OPEN_STREAMS: usize = 64;
pub const DEFAULT_AGENT_JOB_TIMEOUT_MINUTES: u32 = 90;
/// Smallest value a gateway ceiling or timeout may take.
pub const GATEWAY_MIN_VALUE: usize = 1;
