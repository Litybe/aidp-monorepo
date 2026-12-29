use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Body of a `PUT` replacing the active servers.
#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct McpHubListInput {
    pub enabled: BTreeSet<String>,
}
