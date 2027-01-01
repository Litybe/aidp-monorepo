use std::path::Path;

/// The ticket worktree to ensure: `base` is the branch of `origin` it starts from, if not the default.
#[derive(Debug, Clone, Copy)]
pub struct EnsureRequest<'a> {
    pub project: &'a Path,
    pub vault: &'a Path,
    pub repo: &'a str,
    pub key: &'a str,
    pub copy: &'a [String],
    pub base: Option<&'a str>,
}
