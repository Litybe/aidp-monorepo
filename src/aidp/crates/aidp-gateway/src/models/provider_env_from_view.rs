use serde::Serialize;

/// One `env_from` link as the settings page sees it: variable names only, never a value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProviderEnvFromView {
    pub name: String,
    pub source: String,
    pub defined: bool,
}
