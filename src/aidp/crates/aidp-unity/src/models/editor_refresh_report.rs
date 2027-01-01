use super::enums::RefreshStatus;
use serde::Serialize;

/// The outcome of the compile refresh asked of the open editor.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct EditorRefreshReport {
    pub status: RefreshStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub errors: Option<usize>,
}

impl EditorRefreshReport {
    pub fn status(status: RefreshStatus) -> Self {
        EditorRefreshReport {
            status,
            id: None,
            errors: None,
        }
    }
}
