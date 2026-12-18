use super::constants::sync::REFRESH_SKIPPED;
use serde::Serialize;

/// The outcome of the compile refresh asked of the open editor.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EditorRefreshReport {
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub errors: Option<usize>,
}

impl EditorRefreshReport {
    pub fn status(status: &str) -> Self {
        EditorRefreshReport {
            status: status.to_string(),
            id: None,
            errors: None,
        }
    }
}

impl Default for EditorRefreshReport {
    fn default() -> Self {
        EditorRefreshReport::status(REFRESH_SKIPPED)
    }
}
