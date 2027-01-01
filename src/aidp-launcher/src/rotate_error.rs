use std::path::PathBuf;

/// Why the log of the previous run stayed in place.
#[derive(Debug, thiserror::Error)]
pub enum RotateError {
    #[error("{dir}: {source}")]
    CreateDir {
        dir: PathBuf,
        source: std::io::Error,
    },
    #[error("cannot remove the empty log {log}: {source}")]
    RemoveEmpty {
        log: PathBuf,
        source: std::io::Error,
    },
    #[error(
        "cannot move the previous log {log} to {previous}: {source} (is the previous process \
         still running and holding the file?)"
    )]
    Move {
        log: PathBuf,
        previous: PathBuf,
        source: std::io::Error,
    },
}
