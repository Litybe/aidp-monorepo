use aidp_api_types::ModelChoice;
use aidp_provider_stdio::models::cli_provider::CliProvider;
use aidp_provider_stdio::models::listed_models::ListedModels;

/// Runs the Antigravity CLI through an injected `ProcessRunner` under one configured provider id.
pub type AntigravityProvider = CliProvider<AntigravityCli>;

/// What the Antigravity provider holds beyond the shared launch.
#[derive(Default)]
pub struct AntigravityCli {
    /// The models `agy models` printed, read once in the background.
    pub(crate) listing: ListedModels<ModelChoice>,
}
