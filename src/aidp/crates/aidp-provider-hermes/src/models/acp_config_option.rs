use serde::Deserialize;
use serde_json::Value;

use super::acp_config_value::AcpConfigValue;
use crate::lenient::read;

/// One entry of `configOptions`.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AcpConfigOption {
    #[serde(default, deserialize_with = "crate::lenient::field")]
    pub id: Option<String>,
    #[serde(default, deserialize_with = "crate::lenient::field")]
    pub current_value: Option<String>,
    #[serde(default, deserialize_with = "crate::lenient::field")]
    pub options: Vec<Value>,
}

impl AcpConfigOption {
    /// The option `id` of a `configOptions` array.
    pub fn find(config_options: &Value, id: &str) -> Option<Self> {
        config_options
            .as_array()?
            .iter()
            .map(read::<Self>)
            .find(|option| option.id.as_deref() == Some(id))
    }

    pub fn values(&self) -> impl Iterator<Item = AcpConfigValue> + '_ {
        self.options.iter().map(read::<AcpConfigValue>)
    }
}
