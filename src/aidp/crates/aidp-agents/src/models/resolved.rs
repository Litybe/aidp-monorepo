use std::collections::BTreeMap;

/// The provider chosen for a stage, its concrete model, if any, and its configured environment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolved {
    pub provider: String,
    pub model: Option<String>,
    pub env: BTreeMap<String, String>,
}
