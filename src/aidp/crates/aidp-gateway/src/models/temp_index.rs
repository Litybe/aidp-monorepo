use std::path::PathBuf;

/// Temporary git index file, deleted on drop.
pub struct TempIndex(pub PathBuf);

impl Drop for TempIndex {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}
