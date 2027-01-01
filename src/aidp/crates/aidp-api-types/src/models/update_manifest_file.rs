use serde::Deserialize;

/// One packaged file: path relative to the package root, lowercase hex sha256, byte size.
#[derive(Debug, Clone, Deserialize)]
pub struct UpdateManifestFile {
    pub path: String,
    pub sha256: String,
    pub size: u64,
}
