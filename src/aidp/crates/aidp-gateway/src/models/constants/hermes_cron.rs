//! Where the Hermes cron store lives and which keys of a job the API reads.

pub use aidp_agents::config::HERMES_PROGRAM;
pub use aidp_util::env::HERMES_BIN_ENV;

pub const CRON_DIR: &str = "cron";
pub const JOBS_FILE: &str = "jobs.json";
pub const STATE_KEY: &str = "state";
pub const CRON_ARG: &str = "cron";
pub const PAUSE_ARG: &str = "pause";
pub const RESUME_ARG: &str = "resume";
pub const MAX_ID_LEN: usize = 128;
pub const COMMAND_TIMEOUT_MS: u64 = 15_000;
pub const NO_HERMES_MESSAGE: &str = "hermes executable not found";
