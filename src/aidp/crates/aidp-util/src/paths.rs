//! Directories of the current user.

use std::ffi::OsString;
use std::path::PathBuf;

use crate::env::HERMES_HOME_ENV;

const HOME_VARIABLES: [&str; 2] = ["USERPROFILE", "HOME"];
const LOCAL_APP_DATA_VARIABLE: &str = "LOCALAPPDATA";
const HERMES_APP_DATA_DIR: &str = "hermes";
const HERMES_HOME_DIR: &str = ".hermes";

/// Where Hermes may keep its files: a non-empty `$HERMES_HOME` alone, else `%LOCALAPPDATA%/hermes`
/// then `~/.hermes`.
pub fn hermes_homes(lookup: impl Fn(&str) -> Option<OsString>) -> Vec<PathBuf> {
    let set = |name: &str| {
        lookup(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    if let Some(home) = set(HERMES_HOME_ENV) {
        return vec![home];
    }
    let local = set(LOCAL_APP_DATA_VARIABLE).map(|dir| dir.join(HERMES_APP_DATA_DIR));
    let user = HOME_VARIABLES
        .into_iter()
        .find_map(set)
        .map(|dir| dir.join(HERMES_HOME_DIR));
    [local, user].into_iter().flatten().collect()
}

/// The user's home directory: `USERPROFILE` first, then `HOME`; `None` when neither is set.
pub fn home_dir() -> Option<PathBuf> {
    HOME_VARIABLES
        .into_iter()
        .find_map(std::env::var_os)
        .map(PathBuf::from)
}

#[cfg(test)]
#[path = "../tests/unit/paths_tests.rs"]
mod tests;
