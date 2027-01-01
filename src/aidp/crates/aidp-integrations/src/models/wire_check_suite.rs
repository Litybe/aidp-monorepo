//! The suite of a check run.

use crate::models::wire_workflow_run::WireWorkflowRun;
use serde::Deserialize;

/// The suite of a check run.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WireCheckSuite {
    #[serde(deserialize_with = "crate::lenient::value")]
    pub workflow_run: Option<WireWorkflowRun>,
}
