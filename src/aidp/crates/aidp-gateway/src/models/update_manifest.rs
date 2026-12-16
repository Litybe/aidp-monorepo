use super::update_manifest_file::UpdateManifestFile;
use serde::Deserialize;

/// `manifest.json` of a release: the version and the checksum of every packaged file.
#[derive(Debug, Clone, Deserialize)]
pub struct UpdateManifest {
    pub version: String,
    pub files: Vec<UpdateManifestFile>,
}
