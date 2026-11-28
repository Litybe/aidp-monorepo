use serde::Deserialize;

/// One `env_from` link of a `PUT`: the child variable and the daemon variable it reads at launch.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ProviderEnvFromInput {
    pub name: String,
    pub source: String,
}
