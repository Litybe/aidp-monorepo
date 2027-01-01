use aidp_agents::RouteKind;
use std::path::PathBuf;

/// The flags of `aidp agents route`.
pub struct AgentRouteArgs {
    pub role: String,
    pub model: String,
    pub kind: RouteKind,
    pub template: Option<String>,
    pub stage: Option<String>,
    pub prompt: Option<String>,
    pub prompt_file: Option<PathBuf>,
}
