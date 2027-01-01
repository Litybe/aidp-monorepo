//! The error of a child that outlived its limit.

use std::time::Duration;

/// Carried by the `TimedOut` I/O error of `output`; the whole process tree has been stopped.
#[derive(Debug, thiserror::Error)]
#[error("{program} stopped after {} s without finishing", limit.as_secs())]
pub struct ProcessTimedOut {
    pub program: String,
    pub limit: Duration,
}
