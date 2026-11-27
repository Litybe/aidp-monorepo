use serde::Serialize;

/// One environment variable of a provider as the settings page sees it; a secret has no value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProviderEnvView {
    pub name: String,
    pub secret: bool,
    pub set: bool,
    pub value: Option<String>,
}
