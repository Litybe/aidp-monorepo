use aidp_api_types::UpdateWhen;
use serde::{Deserialize, Serialize};

/// `updates/apply.json`: the install the launcher performs. The daemon writes it, never applies it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UpdateApplyFile {
    pub version: String,
    pub dir: String,
    pub when: UpdateWhen,
    /// Set by the launcher once the swap started.
    #[serde(default)]
    pub applying: bool,
}
