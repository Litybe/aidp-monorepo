use crate::lenient_body::lenient;
use serde::Deserialize;
use serde_json::Value;

/// The body of an automation create or update; `trigger`, `action` and `delivery` are parsed apart
/// so that each names itself when it is invalid.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct AutomationUpsert {
    #[serde(deserialize_with = "lenient")]
    pub id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    pub name: Option<String>,
    #[serde(deserialize_with = "lenient")]
    pub description: Option<String>,
    #[serde(deserialize_with = "lenient")]
    pub enabled: Option<bool>,
    pub trigger: Value,
    pub action: Value,
    pub delivery: Option<Value>,
}
