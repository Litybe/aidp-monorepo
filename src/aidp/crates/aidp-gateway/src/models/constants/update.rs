//! Names of the update package, its files and the routes of `/api/update`.

pub use crate::models::constants::http_status::{
    STATUS_ACCEPTED, STATUS_BAD_REQUEST, STATUS_CONFLICT, STATUS_FORBIDDEN, STATUS_OK,
};

pub const SEGMENT_UPDATE: &str = "update";
pub const SEGMENT_DOWNLOAD: &str = "download";
pub const SEGMENT_APPLY: &str = "apply";
pub const UPDATES_DIR: &str = "updates";
pub const MANIFEST_FILE: &str = "manifest.json";
pub const APPLY_FILE: &str = "apply.json";
pub const LAST_ERROR_FILE: &str = "last-error.json";
pub const TEMP_SUFFIX: &str = ".tmp";
pub const DOWNLOAD_SUBDIR: &str = "download";
pub const RELEASE_REPO: &str = "Litybe/aidp-monorepo";
pub const ZIP_PATTERN: &str = "aidp-suite-*-windows-x64.zip";
pub const GH_RELEASE: &str = "release";
pub const GH_VIEW: &str = "view";
pub const GH_DOWNLOAD: &str = "download";
pub const GH_REPO_FLAG: &str = "--repo";
pub const GH_JSON_FLAG: &str = "--json";
pub const GH_JQ_FLAG: &str = "--jq";
pub const GH_TAG_FIELD: &str = "tagName";
pub const GH_TAG_JQ: &str = ".tagName";
pub const GH_PATTERN_FLAG: &str = "-p";
pub const GH_DIR_FLAG: &str = "-D";
pub const TAR_PROGRAM: &str = "tar";
pub const TAR_WINDOWS_RELATIVE: &str = "System32\\tar.exe";
pub const SYSTEM_ROOT_ENV: &str = "SystemRoot";
pub const TAR_EXTRACT_FLAG: &str = "-xf";
pub const TAR_DIR_FLAG: &str = "-C";
pub const TAG_PREFIX: char = 'v';
pub const CHECK_TTL_SECS: u64 = 3600;
pub const NOT_LOOPBACK_MESSAGE: &str = "update actions are accepted from the loopback address only";
pub const NO_PACKAGE_MESSAGE: &str = "no verified update package is downloaded";
pub const NO_RELEASE_MESSAGE: &str = "no release was found yet";
/// What `gh release view` prints when the repo has no release at all.
pub const GH_NO_RELEASE_STDERR: &str = "release not found";
pub const BAD_BODY_MESSAGE: &str = "body must be {\"when\": \"idle\" | \"now\"}";
pub const UNSAFE_PATH_MESSAGE: &str = "manifest path escapes the package";
pub const VERSION_MISMATCH_MESSAGE: &str = "manifest version differs from the release";
pub const NO_ZIP_MESSAGE: &str = "the release carries no package zip";
pub const TAR_LIST_FLAG: &str = "-tf";
pub const CHECK_TIMEOUT_SECS: u64 = 60;
pub const DOWNLOAD_TIMEOUT_SECS: u64 = 900;
pub const TAR_TIMEOUT_SECS: u64 = 300;
pub const TIMEOUT_MESSAGE: &str = "command timed out";
pub const UNSAFE_ENTRY_MESSAGE: &str = "archive entry escapes the package";
pub const UNLISTED_FILE_MESSAGE: &str = "file absent from the manifest";
pub const APPLYING_MESSAGE: &str = "an update is being installed";
pub const DOWNLOADING_MESSAGE: &str = "an update is downloading";
