use std::path::PathBuf;

/// What `aidp vault archive-legacy` was asked to do.
#[derive(Debug, Clone)]
pub struct LegacyArchiveOptions {
    pub vault_root: PathBuf,
    pub state_dir: PathBuf,
    pub apply: bool,
    pub force: bool,
}
