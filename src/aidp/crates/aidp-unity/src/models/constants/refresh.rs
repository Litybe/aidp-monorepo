//! Names of the compile gate of the open editor: its waits, result fields and verdict texts.

pub const REQUEST_ID_PREFIX: &str = "refresh-";
pub const POLL_INTERVAL_MILLIS: u64 = 2000;

pub const REASON_NOT_UNITY_PROJECT: &str = "not-a-unity-project";
pub const REASON_EDITOR_CLOSED: &str = "unity-editor-closed";
pub const BLOCKED_UNITY_EDITOR: &str = "blocked: unity-editor";
pub const MESSAGE_NOT_UNITY_PROJECT: &str = "no Unity project in the workspace";
pub const MESSAGE_EDITOR_CLOSED: &str = "no Unity editor open on the workspace";
pub const MESSAGE_GATE_OK: &str = "compile gate ok";
pub const MESSAGE_GATE_FAILED: &str = "compile gate failed";
