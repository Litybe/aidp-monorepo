//! The warnings a stage envelope raises about its own run.

use crate::models::workflow_result::lenient;
use serde::Deserialize;
use serde_json::Value;

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct EnvelopeSignals {
    #[serde(deserialize_with = "lenient")]
    pub skills_not_loaded: Option<Vec<Value>>,
}
