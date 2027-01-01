use std::path::PathBuf;

/// A temporary file handed to a subprocess as `--body-file`; removed when dropped.
#[derive(Debug)]
pub struct TempBody(pub PathBuf);

impl Drop for TempBody {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}
