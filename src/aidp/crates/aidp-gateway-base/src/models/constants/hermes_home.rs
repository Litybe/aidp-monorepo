//! Environment variables and directory names for the Hermes home folder.

pub use aidp_util::env::HERMES_HOME_ENV;

pub const LOCAL_APP_DATA_ENV: &str = aidp_util::env::LOCAL_APP_DATA_ENV;
pub const USER_PROFILE_ENV: &str = aidp_util::env::USER_PROFILE_ENV;
pub const HOME_ENV: &str = aidp_util::env::HOME_ENV;
pub const HERMES_DIR: &str = aidp_util::names::HERMES_APP_DIR;
pub const HERMES_HOME_DIR: &str = aidp_util::paths::HERMES_HOME_DIR;
/// Where Hermes tells its agents to write temporary files, under its home.
pub const SCRATCH_DIR: &str = "cache/scratch";
