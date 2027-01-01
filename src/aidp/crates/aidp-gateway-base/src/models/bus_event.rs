use serde::{Deserialize, Serialize};
use serde_json::Value;

/// One event of the in-process bus, as `Bus::emit` publishes it.
/// Fields are declared in key order so that it serializes to the same bytes.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct BusEvent {
    #[serde(default)]
    pub data: Value,
    #[serde(default)]
    pub id: u64,
    #[serde(default)]
    pub ts: i64,
    #[serde(rename = "type")]
    pub ty: String,
}
