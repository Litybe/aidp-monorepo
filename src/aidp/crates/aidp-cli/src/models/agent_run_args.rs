use std::path::PathBuf;

/// The flags of `aidp agents run`.
pub struct AgentRunArgs {
    pub provider: String,
    pub agent: Option<String>,
    pub model: String,
    pub permission_mode: String,
    pub prompt: Option<String>,
    pub prompt_file: Option<PathBuf>,
    pub timeout_secs: u64,
}
