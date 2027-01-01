use serde::Serialize;

/// How the compile refresh asked of the open editor ended.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RefreshStatus {
    #[default]
    Skipped,
    Ok,
    CompileErrors,
    Timeout,
    EditorClosed,
}
