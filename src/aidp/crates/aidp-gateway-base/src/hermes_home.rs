//! Locates files inside the Hermes home directory across supported layouts.

use crate::models::constants::hermes_home::*;
use std::path::{Path, PathBuf};

/// First existing `relative` file in `explicit`, `local_app_data/hermes`, or `home/.hermes`.
pub fn find_file_in(
    explicit: Option<&Path>,
    local_app_data: Option<&Path>,
    home: Option<&Path>,
    relative: &Path,
) -> Option<PathBuf> {
    let explicit_dir = explicit
        .filter(|dir| !dir.as_os_str().is_empty())
        .map(Path::to_path_buf);
    let local_dir = local_app_data.map(|dir| dir.join(HERMES_DIR));
    let home_dir = home.map(|dir| dir.join(HERMES_HOME_DIR));
    [explicit_dir, local_dir, home_dir]
        .into_iter()
        .flatten()
        .map(|dir| dir.join(relative))
        .find(|path| path.is_file())
}

/// First existing `relative` file in `$HERMES_HOME`, `%LOCALAPPDATA%/hermes`, or `~/.hermes`.
pub fn find_file(relative: &Path) -> Option<PathBuf> {
    let explicit = std::env::var_os(HERMES_HOME_ENV).map(PathBuf::from);
    let local = std::env::var_os(LOCAL_APP_DATA_ENV).map(PathBuf::from);
    let home = std::env::var_os(USER_PROFILE_ENV)
        .or_else(|| std::env::var_os(HOME_ENV))
        .map(PathBuf::from);
    find_file_in(
        explicit.as_deref(),
        local.as_deref(),
        home.as_deref(),
        relative,
    )
}

#[cfg(test)]
#[path = "../tests/unit/hermes_home_tests.rs"]
mod tests;
