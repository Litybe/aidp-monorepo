//! The Workflow result object and its stage envelopes. Agents write them, so a field of an
//! unexpected type reads as absent instead of failing the whole result.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value};

/// What `reconcile` reads of a result object.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct WorkflowResult {
    #[serde(deserialize_with = "lenient")]
    pub status: Option<String>,
    /// Envelope per stage name, and per `<stage>#<task_id>`.
    #[serde(deserialize_with = "lenient")]
    pub results: Option<Map<String, Value>>,
    #[serde(deserialize_with = "lenient")]
    pub guard_findings: Option<Vec<Value>>,
}

impl WorkflowResult {
    pub fn of(value: &Value) -> Self {
        of_object(value)
    }
}

/// `value` read as `T`; anything but an object carries no field.
pub(crate) fn of_object<T: DeserializeOwned + Default>(value: &Value) -> T {
    value
        .is_object()
        .then(|| T::deserialize(value).ok())
        .flatten()
        .unwrap_or_default()
}

pub(crate) fn lenient<'de, D: Deserializer<'de>, T: DeserializeOwned>(
    deserializer: D,
) -> Result<Option<T>, D::Error> {
    Ok(serde_json::from_value(Value::deserialize(deserializer)?).ok())
}
