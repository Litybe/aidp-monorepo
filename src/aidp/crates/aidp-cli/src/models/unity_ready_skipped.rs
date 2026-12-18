//! What `flow unity-ready` prints when there is nothing to ready.

use serde::Serialize;

/// The `unity.ready` outputs of a flow whose workspace holds no Unity project.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct UnityReadySkipped {
    pub skipped: bool,
    pub reason: String,
    pub message: String,
}
