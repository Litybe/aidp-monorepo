//! Where the Hermes cron store lives and which keys of a job the API reads.

pub const CRON_DIR: &str = "cron";
pub const JOBS_FILE: &str = "jobs.json";
pub const JOBS_KEY: &str = "jobs";
pub const ID_KEY: &str = "id";
pub const NAME_KEY: &str = "name";
pub const ENABLED_KEY: &str = "enabled";
pub const STATE_KEY: &str = "state";
pub const SCHEDULE_DISPLAY_KEY: &str = "schedule_display";
pub const NEXT_RUN_KEY: &str = "next_run_at";
pub const LAST_RUN_KEY: &str = "last_run_at";
pub const LAST_STATUS_KEY: &str = "last_status";
pub const HERMES_BIN_ENV: &str = "AIDP_HERMES_BIN";
pub const HERMES_PROGRAM: &str = "hermes";
pub const CRON_ARG: &str = "cron";
pub const PAUSE_ARG: &str = "pause";
pub const RESUME_ARG: &str = "resume";
pub const ENABLED_BODY_KEY: &str = "enabled";
pub const MAX_ID_LEN: usize = 128;
pub const COMMAND_TIMEOUT_MS: u64 = 15_000;
pub const POLL_INTERVAL_MS: u64 = 25;
pub const ID_EXTRA_CHARS: &str = "-_.";
pub const NO_HERMES_MESSAGE: &str = "hermes executable not found";
pub const TIMEOUT_MESSAGE: &str = "hermes cron command timed out";
pub const INVALID_ID_MESSAGE: &str = "invalid cron job id";
pub const JOB_NOT_FOUND_MESSAGE: &str = "cron job not found";
pub const ENABLED_REQUIRED_MESSAGE: &str = "body must be {\"enabled\": true|false}";
