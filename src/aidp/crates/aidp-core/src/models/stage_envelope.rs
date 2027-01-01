//! The envelope one stage or plan task replies with.

use crate::models::envelope_metrics::EnvelopeMetrics;
use crate::models::envelope_signals::EnvelopeSignals;
use crate::models::workflow_result::{lenient, of_object};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value};

/// The reply of one stage or plan task.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct StageEnvelope {
    #[serde(deserialize_with = "lenient")]
    pub status: Option<String>,
    #[serde(deserialize_with = "lenient_object")]
    pub metrics: Option<EnvelopeMetrics>,
    #[serde(deserialize_with = "lenient")]
    pub outputs: Option<Map<String, Value>>,
    #[serde(deserialize_with = "lenient")]
    pub summary: Option<String>,
    #[serde(deserialize_with = "lenient")]
    pub follow_ups: Option<Vec<Value>>,
    #[serde(deserialize_with = "lenient_object")]
    pub signals: Option<EnvelopeSignals>,
}

impl StageEnvelope {
    pub fn of(value: &Value) -> Self {
        of_object(value)
    }
}

/// `lenient` for a nested struct: a derived struct would also read an array, field by position.
fn lenient_object<'de, D: Deserializer<'de>, T: DeserializeOwned>(
    deserializer: D,
) -> Result<Option<T>, D::Error> {
    let value = Value::deserialize(deserializer)?;
    Ok(value
        .is_object()
        .then(|| serde_json::from_value(value).ok())
        .flatten())
}
