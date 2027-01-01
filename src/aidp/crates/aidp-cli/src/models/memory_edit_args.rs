use crate::args::memory::ProjectArg;

/// The flags of `aidp memory edit`.
pub struct MemoryEditArgs {
    pub id: String,
    pub project: ProjectArg,
    pub kind: Option<String>,
    pub title: Option<String>,
    pub text: Option<String>,
    pub route: Option<String>,
    pub paths: Vec<String>,
    pub tags: Vec<String>,
    pub confidence: Option<f64>,
}
