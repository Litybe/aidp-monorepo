//! Process-wide binding of a vault root to the state database its code must use.

use crate::db::StateDb;
use crate::paths::{db_path, default_state_dir};
use crate::plain_path::plain_path;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

type Bindings = Vec<(PathBuf, Arc<StateDb>)>;

static BINDINGS: OnceLock<Mutex<Bindings>> = OnceLock::new();

fn bindings() -> std::sync::MutexGuard<'static, Bindings> {
    BINDINGS
        .get_or_init(|| Mutex::new(Vec::new()))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

static CANONICAL: OnceLock<Mutex<HashMap<PathBuf, PathBuf>>> = OnceLock::new();

/// `path.canonicalize()`, remembered per process for an absolute path that exists: resolving it
/// costs several system calls and the dispatcher asks on every tick. A relative path is resolved
/// each time, it follows the current directory.
fn canonical_of(path: &Path) -> Option<PathBuf> {
    if path.is_relative() {
        return Some(plain_path(&path.canonicalize().ok()?));
    }
    let known = CANONICAL.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(found) = known
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .get(path)
    {
        return Some(found.clone());
    }
    let canonical = plain_path(&path.canonicalize().ok()?);
    known
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .insert(path.to_path_buf(), canonical.clone());
    Some(canonical)
}

/// Resolves symlinks of the longest existing ancestor so equal vaults compare equal, in the plain
/// spelling (never `\\?\`).
pub fn normalize(path: &Path) -> PathBuf {
    let mut tail = Vec::new();
    let mut head = path.to_path_buf();
    loop {
        if let Some(canonical) = canonical_of(&head) {
            return tail
                .iter()
                .rev()
                .fold(canonical, |acc, part| acc.join(part));
        }
        match (
            head.file_name().map(|name| name.to_os_string()),
            head.parent(),
        ) {
            (Some(name), Some(parent)) => {
                tail.push(name);
                head = parent.to_path_buf();
            }
            _ => return plain_path(path),
        }
    }
}

/// Makes `database` the one every `resolve_for_vault(vault_root)` returns.
pub fn bind_vault(vault_root: &Path, database: Arc<StateDb>) {
    let root = normalize(vault_root);
    let mut bound = bindings();
    bound.retain(|(existing, _)| *existing != root);
    bound.push((root, database));
}

/// The databases currently bound to a vault.
pub fn bound_databases() -> Vec<Arc<StateDb>> {
    bindings()
        .iter()
        .map(|(_, database)| database.clone())
        .collect()
}

/// Removes the binding of `vault_root`, if any.
pub fn unbind_vault(vault_root: &Path) {
    let root = normalize(vault_root);
    bindings().retain(|(existing, _)| *existing != root);
}

/// The database of `vault_root` and the bound root it was found under.
/// A binding on the vault or its nearest bound ancestor wins; otherwise the
/// default shared database of the process state directory.
pub fn resolve_for_vault(vault_root: &Path) -> anyhow::Result<(Arc<StateDb>, PathBuf)> {
    let root = normalize(vault_root);
    let found = bindings()
        .iter()
        .filter(|(bound, _)| root.starts_with(bound))
        .max_by_key(|(bound, _)| bound.components().count())
        .map(|(bound, database)| (database.clone(), bound.clone()));
    if let Some(found) = found {
        return Ok(found);
    }
    let database = StateDb::shared(&db_path(&default_state_dir()?))?;
    Ok((database, root))
}

/// A throwaway state directory bound to a vault, for tests; unbound and deleted on drop.
pub struct IsolatedState {
    vault_root: PathBuf,
    state_dir: tempfile::TempDir,
}

impl IsolatedState {
    /// Binds `vault_root` (and everything under it) to a fresh database in a temp state directory.
    pub fn bind(vault_root: &Path) -> anyhow::Result<IsolatedState> {
        let state_dir = tempfile::Builder::new().prefix("aidp-state-").tempdir()?;
        let database = StateDb::shared_throwaway(&crate::paths::db_path(state_dir.path()))?;
        bind_vault(vault_root, database);
        Ok(IsolatedState {
            vault_root: vault_root.to_path_buf(),
            state_dir,
        })
    }

    /// The temp state directory (database and hand-editable config files).
    pub fn state_dir(&self) -> &Path {
        self.state_dir.path()
    }
}

impl Drop for IsolatedState {
    fn drop(&mut self) {
        unbind_vault(&self.vault_root);
    }
}

#[cfg(test)]
#[path = "../tests/unit/vault_binding_tests.rs"]
mod tests;
