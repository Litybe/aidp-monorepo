//! Where the Hermes cron store lives and which keys of a job the API reads.

pub const CRON_DIR: &str = "cron";
pub const JOBS_FILE: &str = "jobs.json";
pub const CRON_ARG: &str = "cron";
pub const MAX_ID_LEN: usize = 128;
pub const COMMAND_TIMEOUT_MS: u64 = 15_000;
pub const NO_HERMES_MESSAGE: &str = "hermes executable not found";
