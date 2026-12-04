/// An interactive session the registry says a provider owns: the only rows that provider is handed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnedSession {
    pub session_id: String,
    pub cwd: String,
    pub title: String,
    pub started_at_ms: i64,
}
