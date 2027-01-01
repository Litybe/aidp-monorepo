use serde::Deserialize;

/// One value a config option offers.
#[derive(Debug, Default, Deserialize)]
pub struct AcpConfigValue {
    #[serde(default, deserialize_with = "crate::lenient::field")]
    pub value: Option<String>,
    #[serde(default, deserialize_with = "crate::lenient::field")]
    pub name: Option<String>,
}
