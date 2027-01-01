use serde::{Deserialize, Serialize};

/// What drives a run: the Workflow tool or the daemon.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub enum RunMode {
    Workflow,
    Native,
    Other(String),
}

impl RunMode {
    pub fn as_str(&self) -> &str {
        match self {
            RunMode::Workflow => "workflow",
            RunMode::Native => "native",
            RunMode::Other(text) => text,
        }
    }
}

impl From<&str> for RunMode {
    fn from(text: &str) -> Self {
        match text {
            "workflow" => RunMode::Workflow,
            "native" => RunMode::Native,
            other => RunMode::Other(other.to_string()),
        }
    }
}

impl From<String> for RunMode {
    fn from(text: String) -> Self {
        Self::from(text.as_str())
    }
}

impl From<RunMode> for String {
    fn from(value: RunMode) -> Self {
        value.as_str().to_string()
    }
}
