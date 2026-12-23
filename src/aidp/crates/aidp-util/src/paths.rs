//! Directories of the current user.

use std::path::PathBuf;

const HOME_VARIABLES: [&str; 2] = ["USERPROFILE", "HOME"];

/// The user's home directory: `USERPROFILE` first, then `HOME`; `None` when neither is set.
pub fn home_dir() -> Option<PathBuf> {
    HOME_VARIABLES
        .into_iter()
        .find_map(std::env::var_os)
        .map(PathBuf::from)
}
