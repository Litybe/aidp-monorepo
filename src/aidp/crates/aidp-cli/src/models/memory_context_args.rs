use crate::args::memory::ProjectArg;

/// The flags of `aidp memory context`.
pub struct MemoryContextArgs {
    pub project: ProjectArg,
    pub issue: Option<String>,
    pub route: Option<String>,
    pub stage: Option<String>,
    pub budget: usize,
    pub lexical: bool,
    pub domains: Vec<String>,
    pub agent_type: Option<String>,
}
