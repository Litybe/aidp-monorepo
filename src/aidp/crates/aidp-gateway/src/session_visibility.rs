//! Which external sessions the session lists hide: those living in the vault or in the app-data folders.

use crate::models::constants::hermes_home::LOCAL_APP_DATA_ENV;
use std::path::{Path, PathBuf};

const APPDATA_ENV: &str = "APPDATA";

fn path_components(path: &str) -> Vec<String> {
    let plain = aidp_state::plain_path_str(path);
    plain
        .split(['/', '\\'])
        .filter(|part| !part.is_empty())
        .map(|part| {
            if cfg!(windows) {
                part.to_lowercase()
            } else {
                part.to_string()
            }
        })
        .collect()
}

/// True when `cwd` is one of `roots` or inside it, compared by path components.
pub fn is_under_any(cwd: &str, roots: &[&Path]) -> bool {
    let cwd = path_components(cwd);
    roots.iter().any(|root| {
        let root = path_components(&root.to_string_lossy());
        !root.is_empty() && cwd.starts_with(&root)
    })
}

/// True for a session whose `cwd` lives in the vault or in `%APPDATA%` / `%LOCALAPPDATA%`.
/// An empty `cwd` is kept.
pub fn hidden_session_cwd(cwd: &str, vault: &Path) -> bool {
    let app_dirs: Vec<PathBuf> = [APPDATA_ENV, LOCAL_APP_DATA_ENV]
        .iter()
        .filter_map(std::env::var_os)
        .map(PathBuf::from)
        .collect();
    let mut roots: Vec<&Path> = app_dirs.iter().map(PathBuf::as_path).collect();
    roots.push(vault);
    is_under_any(cwd, &roots)
}

#[cfg(test)]
#[path = "../tests/unit/session_visibility_tests.rs"]
mod tests;
