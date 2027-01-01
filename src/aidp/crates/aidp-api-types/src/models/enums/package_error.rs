use std::fmt;

use crate::models::constants::update_package::UNSAFE_PATH_MESSAGE;

/// Why an update package does not hold; `Display` is the daemon's wording.
#[derive(Debug)]
pub enum PackageError {
    Manifest(serde_json::Error),
    UnsafePath(String),
    Unreadable {
        path: String,
        source: std::io::Error,
    },
    Size {
        path: String,
        found: u64,
        expected: u64,
    },
    Sha(String),
}

impl fmt::Display for PackageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Manifest(error) => error.fmt(f),
            Self::UnsafePath(path) => write!(f, "{UNSAFE_PATH_MESSAGE}: {path}"),
            Self::Unreadable { path, source } => write!(f, "{path}: {source}"),
            Self::Size {
                path,
                found,
                expected,
            } => write!(f, "{path}: size {found}, expected {expected}"),
            Self::Sha(path) => write!(f, "{path}: sha256 mismatch"),
        }
    }
}

impl std::error::Error for PackageError {}
