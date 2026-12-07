use serde::{Deserialize, Serialize};

/// A model a provider offers for a new session, with the efforts it accepts (empty: none).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ModelChoice {
    pub id: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub efforts: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_effort: Option<String>,
}

impl ModelChoice {
    /// A choice labelled by its id, with `efforts` and no default effort.
    pub fn new(id: &str, efforts: &[&str]) -> Self {
        Self {
            id: id.to_string(),
            label: id.to_string(),
            efforts: efforts.iter().map(|effort| (*effort).to_string()).collect(),
            default_effort: None,
        }
    }

    /// True when `effort` is one of the efforts this model accepts.
    pub fn accepts(&self, effort: &str) -> bool {
        self.efforts.iter().any(|known| known == effort)
    }
}
