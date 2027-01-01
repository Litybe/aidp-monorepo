//! Why the state database could not be located, opened or read.

use crate::models::constants::paths::{
    DEFAULT_STATE_FORBIDDEN, INHERITED_GATEWAY_DIR_FORBIDDEN, UNRESOLVED_STATE_DIR,
};
use std::path::PathBuf;

/// Failure inside this crate, carried as the inner error of the `anyhow::Error` it returns.
#[derive(Debug, thiserror::Error)]
pub enum StateError {
    #[error("{}", DEFAULT_STATE_FORBIDDEN)]
    DefaultStateForbidden,
    #[error("{}", INHERITED_GATEWAY_DIR_FORBIDDEN)]
    InheritedGatewayDir,
    #[error("{}", UNRESOLVED_STATE_DIR)]
    NoHome,
    #[error("creating {}", path.display())]
    CreateDir {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("opening the state database {}", path.display())]
    Open {
        path: PathBuf,
        #[source]
        source: rusqlite::Error,
    },
    #[error("opening a read connection on {}", path.display())]
    OpenReader {
        path: PathBuf,
        #[source]
        source: rusqlite::Error,
    },
    #[error("{} has no file name", path.display())]
    NoFileName { path: PathBuf },
    #[error("serializing a JSON column")]
    SerializeJson(#[source] serde_json::Error),
    #[error("parsing a JSON column")]
    ParseJson(#[source] serde_json::Error),
}
