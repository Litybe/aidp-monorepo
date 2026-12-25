//! Environment variables and directory names for the Hermes home folder.

pub use aidp_util::env::HERMES_HOME_ENV;

pub const LOCAL_APP_DATA_ENV: &str = "LOCALAPPDATA";
pub const USER_PROFILE_ENV: &str = "USERPROFILE";
pub const HOME_ENV: &str = "HOME";
pub const HERMES_DIR: &str = "hermes";
pub const HERMES_HOME_DIR: &str = ".hermes";
/// Where Hermes tells its agents to write temporary files, under its home.
pub const SCRATCH_DIR: &str = "cache/scratch";
