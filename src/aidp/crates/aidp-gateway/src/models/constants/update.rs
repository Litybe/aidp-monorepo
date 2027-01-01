//! Names of the update package, its files and the routes of `/api/update`.

pub use crate::models::constants::http_status::{
    STATUS_ACCEPTED, STATUS_BAD_REQUEST, STATUS_CONFLICT, STATUS_FORBIDDEN, STATUS_OK,
};

pub const SEGMENT_UPDATE: &str = "update";
pub const SEGMENT_DOWNLOAD: &str = "download";
pub const TEMP_SUFFIX: &str = ".tmp";
pub const RELEASE_REPO: &str = "Litybe/aidp-monorepo";
pub const ZIP_PATTERN: &str = "aidp-suite-*-windows-x64.zip";
pub const GH_RELEASE: &str = "release";
pub const GH_PATTERN_FLAG: &str = "-p";
pub const TAR_WINDOWS_RELATIVE: &str = "System32\\tar.exe";
pub const SYSTEM_ROOT_ENV: &str = "SystemRoot";
pub const TAG_PREFIX: char = 'v';
pub const CHECK_TTL_SECS: u64 = 3600;
pub const NOT_LOOPBACK_MESSAGE: &str = "update actions are accepted from the loopback address only";
pub const NO_RELEASE_MESSAGE: &str = "no release was found yet";
/// What `gh release view` prints when the repo has no release at all.
pub const GH_NO_RELEASE_STDERR: &str = "release not found";
pub const CHECK_TIMEOUT_SECS: u64 = 60;
pub const DOWNLOAD_TIMEOUT_SECS: u64 = 900;
pub const TAR_TIMEOUT_SECS: u64 = 300;
pub const TIMEOUT_MESSAGE: &str = "command timed out";
pub const UNLISTED_FILE_MESSAGE: &str = "file absent from the manifest";
pub const APPLYING_MESSAGE: &str = "an update is being installed";
pub const DOWNLOADING_MESSAGE: &str = "an update is downloading";
