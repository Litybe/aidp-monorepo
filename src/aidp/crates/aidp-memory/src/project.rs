//! Project lookup: registered key or id, else a direct path.

use crate::error::{MemoryError, Result};
use crate::models::constants::paths::PROJECTS_FILE;
use crate::models::project_ref::ProjectRef;
use aidp_util::paths::{path_key, same_path};
use aidp_util::text::read_text_file;
use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
struct Registered {
    #[serde(default)]
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    path: String,
    #[serde(default, rename = "testCheckout")]
    test_checkout: Option<String>,
}

impl Registered {
    fn owns(&self, directory: &str) -> bool {
        same_path(&self.path, directory)
            || self
                .test_checkout
                .as_deref()
                .is_some_and(|checkout| same_path(checkout, directory))
    }
}

fn registry(gateway_dir: Option<&Path>) -> Result<Vec<Registered>> {
    let Some(path) = gateway_dir.map(|dir| dir.join(PROJECTS_FILE)) else {
        return Ok(Vec::new());
    };
    let content = match read_text_file(&path) {
        Ok(content) => content,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(cause) => {
            return Err(MemoryError::Unreadable {
                context: format!("cannot read {}", path.display()),
                cause,
            })
        }
    };
    serde_json::from_str(&content).map_err(|error| MemoryError::Malformed {
        context: format!("invalid {}", path.display()),
        cause: Box::new(error),
    })
}

/// Resolves `--project`: a registered id or name, a directory, or the current directory.
///
/// `gateway_dir` holds the daemon `projects.json`. A linked worktree counts as its main checkout;
/// a registered project is keyed by its name, any other directory by its folder name.
pub fn resolve_project(
    argument: Option<&str>,
    gateway_dir: Option<&Path>,
    cwd: &Path,
) -> Result<ProjectRef> {
    let projects = registry(gateway_dir)?;
    if let Some(name) = argument {
        if let Some(found) = projects
            .iter()
            .find(|project| project.id == name || project.name == name)
        {
            return Ok(ProjectRef {
                key: found.name.clone(),
                root: PathBuf::from(&found.path),
            });
        }
    }
    let directory = match argument {
        Some(raw) => {
            let given = PathBuf::from(raw);
            if given.is_absolute() {
                given
            } else {
                cwd.join(given)
            }
        }
        None => cwd.to_path_buf(),
    };
    if !directory.is_dir() {
        return Err(MemoryError::NotFound(format!(
            "project not found (not registered, not a directory): {}",
            argument.unwrap_or_default()
        )));
    }
    let anchor = aidp_core::vault::main_worktree_root(&directory);
    let wanted = path_key(&anchor.to_string_lossy());
    if let Some(found) = projects.iter().find(|project| project.owns(&wanted)) {
        return Ok(ProjectRef {
            key: found.name.clone(),
            root: PathBuf::from(&found.path),
        });
    }
    let key = anchor
        .file_name()
        .map_or_else(|| wanted.clone(), |name| name.to_string_lossy().to_string());
    Ok(ProjectRef { key, root: anchor })
}

/// True when `key` is the name or the id of a project of the daemon registry.
pub fn is_registered(key: &str, gateway_dir: Option<&Path>) -> Result<bool> {
    Ok(registry(gateway_dir)?
        .iter()
        .any(|project| project.id == key || project.name == key))
}

#[cfg(test)]
#[path = "../tests/unit/project_tests.rs"]
mod tests;
