use serde::Serialize;

/// Where the daemon keeps its state.
#[derive(Serialize)]
pub struct StateDirInfo {
    pub path: String,
}
