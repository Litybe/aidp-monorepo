use serde::{Deserialize, Serialize};

/// Built-in runner a configured provider id launches its agents on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderRunner {
    Claude,
    Gemini,
}
