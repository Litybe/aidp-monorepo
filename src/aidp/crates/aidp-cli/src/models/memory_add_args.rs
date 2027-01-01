use crate::args::memory::ProjectArg;

/// The flags of `aidp memory add`.
pub struct MemoryAddArgs {
    pub project: ProjectArg,
    pub kind: String,
    pub title: String,
    pub text: String,
    pub route: Option<String>,
    pub paths: Vec<String>,
    pub tags: Vec<String>,
    pub refs: Vec<String>,
    pub status: String,
    pub confidence: f64,
    pub supersedes: Option<String>,
    pub force: bool,
}
