use super::enums::unity_console_level::UnityConsoleLevel;
use super::enums::unity_console_source::UnityConsoleSource;
use serde::{Deserialize, Serialize};

/// One entry from Unity's console sources (Editor.log, compile gate, or heartbeat).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct UnityConsoleEntry {
    pub id: String,
    pub level: UnityConsoleLevel,
    pub message: String,
    pub stack: Option<String>,
    pub file: Option<String>,
    pub line: Option<u32>,
    pub source: UnityConsoleSource,
}
