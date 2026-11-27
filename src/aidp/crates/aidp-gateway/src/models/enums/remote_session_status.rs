use serde::Serialize;

/// Lifecycle of a spawned `claude remote-control` server.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum RemoteSessionStatus {
    Starting,
    Running,
    Exited,
    Failed,
}
