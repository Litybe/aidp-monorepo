use serde::{Deserialize, Serialize};

/// One row of the `providers` health report.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderHealth {
    pub id: String,
    pub program: String,
    pub found: bool,
    pub version: Option<String>,
}
