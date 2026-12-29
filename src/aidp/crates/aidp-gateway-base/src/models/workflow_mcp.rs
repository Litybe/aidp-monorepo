use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// What the flow of a session switches on; set by the daemon.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowMcp {
    pub servers: BTreeSet<String>,
    /// The user chose the list of the flow: its pipelines add nothing.
    #[serde(default)]
    pub overridden: bool,
}
