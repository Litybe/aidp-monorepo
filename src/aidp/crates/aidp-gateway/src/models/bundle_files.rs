use std::path::Path;

/// The files of an evidence bundle: the ones written, and the ones the investigation will not find.
#[derive(Debug, Default)]
pub struct BundleFiles {
    pub written: Vec<String>,
    pub missing: Vec<String>,
}

impl BundleFiles {
    /// Files `path` under what `result` says of its write.
    pub fn record<T>(&mut self, path: &Path, result: std::io::Result<T>) {
        let name = path.to_string_lossy().to_string();
        match result {
            Ok(_) => self.written.push(name),
            Err(error) => {
                tracing::warn!(path = %name, %error, "evidence file not written");
                self.missing.push(name);
            }
        }
    }
}
