//! Which external sessions the session lists hide: those living in the vault or in the app-data folders.

use crate::models::constants::hermes_home::LOCAL_APP_DATA_ENV;
use aidp_util::paths::path_key;
use std::path::{Path, PathBuf};

const APPDATA_ENV: &str = "APPDATA";

fn key_components(path: &str) -> Vec<String> {
    path_key(path)
        .split('/')
        .filter(|part| !part.is_empty())
        .map(str::to_owned)
        .collect()
}

/// True when `cwd` is one of `roots` or inside it, at a component boundary.
pub fn is_under_any(cwd: &str, roots: &[&Path]) -> bool {
    let cwd = key_components(cwd);
    roots.iter().any(|root| {
        let root = key_components(&root.to_string_lossy());
        !root.is_empty() && cwd.starts_with(&root)
    })
}

/// True for a session whose `cwd` lives in the vault or in `%APPDATA%` / `%LOCALAPPDATA%`.
/// An empty `cwd` is kept.
pub fn hidden_session_cwd(cwd: &str, vault: Option<&Path>) -> bool {
    let app_dirs: Vec<PathBuf> = [APPDATA_ENV, LOCAL_APP_DATA_ENV]
        .iter()
        .filter_map(std::env::var_os)
        .map(PathBuf::from)
        .collect();
    let mut roots: Vec<&Path> = app_dirs.iter().map(PathBuf::as_path).collect();
    roots.extend(vault);
    is_under_any(cwd, &roots)
}

#[cfg(test)]
#[path = "../tests/unit/session_visibility_tests.rs"]
mod tests;
