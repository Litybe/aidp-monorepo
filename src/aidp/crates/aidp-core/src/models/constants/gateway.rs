//! Defaults of the `gateway:` section of `config.yaml`.

pub const DEFAULT_MAX_LIVE_SESSIONS: usize = 32;
pub const DEFAULT_READ_ONLY_SESSIONS: usize = 3;
pub const DEFAULT_MAX_OPEN_STREAMS: usize = 64;
pub const DEFAULT_AGENT_JOB_TIMEOUT_MINUTES: u32 = 90;
pub const DEFAULT_ACTION_TIMEOUT_SECONDS: u64 = 300;
pub const DEFAULT_GIT_PUSH_TIMEOUT_SECONDS: u64 = 15 * 60;
pub const DEFAULT_UNITY_REFRESH_TIMEOUT_SECONDS: u64 = 11 * 60;
/// Days a final session, flow, run, legacy import or archived ticket keeps its detail; `0` never purges.
pub const DEFAULT_DETAIL_RETENTION_DAYS: u32 = 30;
/// Smallest value a gateway ceiling or timeout may take.
pub const GATEWAY_MIN_VALUE: usize = 1;
