//! The integrity check of an update package, run by the daemon on download and by the launcher
//! before it installs.

use std::path::{Component, Path};

use sha2::{Digest, Sha256};

use crate::models::enums::package_error::PackageError;
use crate::models::update_manifest::UpdateManifest;

/// The manifest written in `text`, a leading byte order mark ignored.
pub fn parse_manifest(text: &str) -> Result<UpdateManifest, PackageError> {
    serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(PackageError::Manifest)
}

fn sha256_hex(path: &Path) -> std::io::Result<String> {
    let mut hasher = Sha256::new();
    std::io::copy(&mut std::fs::File::open(path)?, &mut hasher)?;
    Ok(format!("{:x}", hasher.finalize()))
}

/// Checks every file of `manifest` stays in `dir` and has the listed size and sha256.
pub fn verify_files(dir: &Path, manifest: &UpdateManifest) -> Result<(), PackageError> {
    for file in &manifest.files {
        let relative = Path::new(&file.path);
        if !relative
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
        {
            return Err(PackageError::UnsafePath(file.path.clone()));
        }
        let path = dir.join(relative);
        let unreadable = |source| PackageError::Unreadable {
            path: file.path.clone(),
            source,
        };
        let found = std::fs::metadata(&path).map_err(unreadable)?.len();
        if found != file.size {
            return Err(PackageError::Size {
                path: file.path.clone(),
                found,
                expected: file.size,
            });
        }
        let digest = sha256_hex(&path).map_err(unreadable)?;
        if !digest.eq_ignore_ascii_case(&file.sha256) {
            return Err(PackageError::Sha(file.path.clone()));
        }
    }
    Ok(())
}
