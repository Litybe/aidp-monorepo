//! A GraphQL reply with its errors.

use crate::models::wire_data::WireData;
use serde::Deserialize;
use serde_json::Value;

/// A GraphQL reply with its errors.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WireEnvelope {
    #[serde(deserialize_with = "crate::lenient::value")]
    pub data: Option<WireData>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub errors: Vec<Value>,
}
