use serde::Deserialize;

/// One environment variable of a `PUT`: a value to set, or `keep` to keep the stored one.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ProviderEnvInput {
    pub name: String,
    pub value: Option<String>,
    pub keep: bool,
}
