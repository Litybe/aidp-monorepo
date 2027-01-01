use std::path::{Path, PathBuf};
use tempfile::TempDir;

/// A temporary workspace directory that is automatically cleaned up.
///
/// `TempWorkspace` wraps `tempfile::TempDir` and creates directories with
/// readable tags and random suffixes to aid in debugging concurrent tests
/// and ensure uniqueness across processes.
pub struct TempWorkspace {
    isolated: Option<aidp_state::vault_binding::IsolatedState>,
    inner: TempDir,
}

impl TempWorkspace {
    /// Creates a new temporary workspace with the given tag.
    ///
    /// The directory name will be in the format `aidp-{tag}-{random}`, ensuring
    /// uniqueness both within a single process and across concurrent processes.
    ///
    /// # Panics
    ///
    /// Panics if the temporary directory cannot be created.
    pub fn new(tag: &str) -> TempWorkspace {
        let prefix = format!("aidp-{tag}-");
        let inner = tempfile::Builder::new()
            .prefix(&prefix)
            .tempdir()
            .unwrap_or_else(|e| {
                panic!("Failed to create temp workspace with tag '{}': {}", tag, e)
            });
        let isolated = aidp_state::vault_binding::IsolatedState::bind(inner.path()).ok();
        TempWorkspace { isolated, inner }
    }

    /// The state directory bound to this workspace: the ticket database and the hand-edited config files.
    pub fn state_dir(&self) -> &Path {
        self.isolated
            .as_ref()
            .map(aidp_state::vault_binding::IsolatedState::state_dir)
            .unwrap_or_else(|| self.inner.path())
    }

    /// Returns the path to the workspace directory.
    pub fn path(&self) -> &Path {
        self.inner.path()
    }

    /// Returns a path to a child of the workspace directory.
    pub fn child(&self, rel: &str) -> PathBuf {
        self.path().join(rel)
    }
}

/// A temporary directory bound to its own state database, as `tempfile::TempDir` for tests that start runs.
pub struct BoundTempDir {
    _isolated: Option<aidp_state::vault_binding::IsolatedState>,
    inner: TempDir,
}

/// Creates a [`BoundTempDir`].
///
/// # Panics
///
/// Panics if the temporary directory cannot be created.
pub fn bound_tempdir() -> BoundTempDir {
    let inner = TempDir::new().expect("create a temporary directory");
    let isolated = aidp_state::vault_binding::IsolatedState::bind(inner.path()).ok();
    BoundTempDir {
        _isolated: isolated,
        inner,
    }
}

impl BoundTempDir {
    /// The directory path.
    pub fn path(&self) -> &Path {
        self.inner.path()
    }
}

#[cfg(test)]
#[path = "../tests/unit/temp_workspace_tests.rs"]
mod tests;
