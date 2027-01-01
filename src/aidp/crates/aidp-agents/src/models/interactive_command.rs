use std::collections::BTreeMap;

/// The command that opens an interactive session of a provider.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InteractiveCommand {
    pub program: String,
    pub args: Vec<String>,
    pub env: BTreeMap<String, String>,
    /// Inherited variables the session must not see.
    pub env_remove: Vec<String>,
    /// The id the session will have, when the provider knows it before it runs.
    pub session_id: Option<String>,
}
