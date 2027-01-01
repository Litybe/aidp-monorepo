use serde::Deserialize;

/// What a permission option does, from its `allow_` or `reject_` prefix.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(from = "String")]
pub enum AcpPermissionKind {
    Allow,
    Reject,
    Other,
}

impl From<String> for AcpPermissionKind {
    fn from(kind: String) -> Self {
        if kind.starts_with("allow_") {
            Self::Allow
        } else if kind.starts_with("reject_") {
            Self::Reject
        } else {
            Self::Other
        }
    }
}
