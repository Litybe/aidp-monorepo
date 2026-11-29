use serde::{Deserialize, Serialize};

/// One row of the `providers` health report.
#[derive(Debug, Serialize, Deserialize)]
pub struct ProviderHealth {
    pub id: String,
    pub program: String,
    pub found: bool,
    pub version: Option<String>,
}
