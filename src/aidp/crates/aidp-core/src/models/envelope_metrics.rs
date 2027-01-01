//! The token and duration counts of a stage envelope.

use crate::models::workflow_result::lenient;
use serde::Deserialize;

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct EnvelopeMetrics {
    #[serde(deserialize_with = "lenient")]
    pub tokens_used: Option<u64>,
    #[serde(deserialize_with = "lenient")]
    pub duration_ms: Option<u64>,
}
