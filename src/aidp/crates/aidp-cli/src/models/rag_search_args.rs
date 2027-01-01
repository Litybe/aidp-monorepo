use crate::args::memory::ProjectArg;

/// The flags of `aidp rag search`.
pub struct RagSearchArgs {
    pub query: String,
    pub project: ProjectArg,
    pub source: Option<String>,
    pub path: Option<String>,
    pub k: usize,
    pub budget: usize,
    pub lexical: bool,
    pub domains: Vec<String>,
    pub agent_type: Option<String>,
}
