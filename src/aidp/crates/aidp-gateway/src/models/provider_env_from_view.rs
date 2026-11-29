use serde::Serialize;

/// One `env_from` link as the settings page sees it: variable names only, never a value;
/// `defined` is withheld from a non-loopback peer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProviderEnvFromView {
    pub name: String,
    pub source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub defined: Option<bool>,
}
