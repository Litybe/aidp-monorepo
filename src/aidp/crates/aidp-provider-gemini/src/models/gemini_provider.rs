use aidp_provider_stdio::models::cli_provider::CliProvider;
use aidp_provider_stdio::models::listed_models::ListedModels;

/// Runs the Gemini CLI through an injected `ProcessRunner` under one configured provider id.
pub type GeminiProvider = CliProvider<GeminiCli>;

/// What the Gemini provider holds beyond the shared launch.
#[derive(Default)]
pub struct GeminiCli {
    /// The models `gemini --list-models` printed, read once in the background.
    pub(crate) listing: ListedModels<String>,
}
