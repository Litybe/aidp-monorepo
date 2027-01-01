//! The workflow run behind a check suite.

use crate::models::wire_named::WireNamed;
use serde::Deserialize;

/// The workflow run behind a check suite.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WireWorkflowRun {
    #[serde(deserialize_with = "crate::lenient::value")]
    pub workflow: Option<WireNamed>,
}
