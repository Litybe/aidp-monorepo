//! Where the Hermes cron store lives and which keys of a job the API reads.

pub const LOCAL_APP_DATA_ENV: &str = "LOCALAPPDATA";
pub const USER_PROFILE_ENV: &str = "USERPROFILE";
pub const HOME_ENV: &str = "HOME";
pub const HERMES_DIR: &str = "hermes";
pub const HERMES_HOME_DIR: &str = ".hermes";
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
