use crate::models::enums::origin_kind::OriginKind;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Origin {
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub r#ref: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

impl Origin {
    /// True when this origin's kind is exactly `kind`.
    pub fn is(&self, kind: OriginKind) -> bool {
        self.kind == kind.as_str()
    }

    pub fn new(kind: &str) -> Self {
        Origin {
            kind: kind.to_string(),
            r#ref: None,
            label: None,
        }
    }
}
