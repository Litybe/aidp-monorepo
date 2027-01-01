use serde::Serialize;

/// Why `ensure_ready` could not make the editor ready.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReadyBlock {
    CompileFailed,
    EditorClosed,
    EditorTimeout,
    EditorOpenFailed,
    GitFailed,
}
