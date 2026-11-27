use aidp_agents::ProviderRunner;

/// The command line, environment and task text of one delegated task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DelegatedLaunch {
    pub runner: ProviderRunner,
    pub program: String,
    pub arguments: Vec<String>,
    pub environment: Vec<(String, String)>,
    pub persona_prefix: Option<String>,
}
