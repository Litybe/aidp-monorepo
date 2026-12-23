use serde::Serialize;

/// One environment variable of a provider as the settings page sees it; a secret has no value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ProviderEnvView {
    pub name: String,
    pub secret: bool,
    pub set: bool,
    pub value: Option<String>,
}
