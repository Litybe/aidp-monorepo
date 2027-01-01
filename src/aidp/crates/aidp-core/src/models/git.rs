//! A commit of the history, and the data of the recording [`crate::git::Git`] fake.

#[cfg(any(test, feature = "testing"))]
use std::collections::BTreeMap;
use std::collections::BTreeSet;
#[cfg(any(test, feature = "testing"))]
use std::path::PathBuf;
#[cfg(any(test, feature = "testing"))]
use std::sync::atomic::AtomicUsize;
#[cfg(any(test, feature = "testing"))]
use std::sync::Mutex;

/// One commit as parsed from `git log`. `files` is the set of paths that
/// commit's tree changed relative to its first parent (`--name-only`).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Commit {
    pub sha: String,
    pub subject: String,
    pub files: BTreeSet<String>,
    pub ts: String,
}

#[cfg(any(test, feature = "testing"))]
/// Per-method call counters for [`RecordingGit`].
#[derive(Debug, Default)]
pub struct GitCallCounts {
    pub head: AtomicUsize,
    pub branch: AtomicUsize,
    pub log: AtomicUsize,
    pub changed: AtomicUsize,
    pub last_commit_date: AtomicUsize,
    pub is_usable: AtomicUsize,
    pub worktree_list: AtomicUsize,
}

#[cfg(any(test, feature = "testing"))]
/// A fake [`crate::git::Git`] returning canned values and counting calls.
/// Public so other crates' tests can use it too.
#[derive(Default)]
pub struct RecordingGit {
    pub calls: GitCallCounts,
    pub head_value: Option<String>,
    pub branch_value: Option<String>,
    pub log_value: Vec<Commit>,
    pub changed_value: Vec<String>,
    pub changed_error: Option<String>,
    pub last_commit_dates: Mutex<BTreeMap<String, String>>,
    pub usable: bool,
    pub worktrees: Vec<PathBuf>,
}

#[cfg(any(test, feature = "testing"))]
impl RecordingGit {
    /// Every canned value empty and `usable: false`.
    pub fn new() -> Self {
        Self::default()
    }
}
