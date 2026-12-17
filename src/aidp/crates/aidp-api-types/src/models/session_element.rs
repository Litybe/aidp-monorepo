use super::enums::session_element_kind::SessionElementKind;
use serde::{Deserialize, Serialize};

/// A file, image, link or attachment a session touched (`GET /api/sessions/:id/elements`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SessionElement {
    pub kind: SessionElementKind,
    /// Absolute file path, or the URL of a web link.
    pub target: String,
    /// Short name shown in the list: the file name, or the host of a link.
    pub name: String,
    /// Epoch milliseconds of the last time the session touched it.
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub at: Option<u64>,
}
