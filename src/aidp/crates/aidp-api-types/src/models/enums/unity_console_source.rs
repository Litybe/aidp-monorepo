use serde::{Deserialize, Serialize};

/// Where a Unity console entry was read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum UnityConsoleSource {
    Compile,
    Heartbeat,
    EditorLog,
}
