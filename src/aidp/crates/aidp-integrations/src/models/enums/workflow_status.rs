use serde::Deserialize;

/// A `gh run` status; a value unknown here keeps its text.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(from = "String")]
pub enum WorkflowStatus {
    Queued,
    InProgress,
    Waiting,
    Pending,
    Requested,
    Completed,
    Unknown(String),
}

impl From<String> for WorkflowStatus {
    fn from(text: String) -> Self {
        match text.as_str() {
            "queued" => Self::Queued,
            "in_progress" => Self::InProgress,
            "waiting" => Self::Waiting,
            "pending" => Self::Pending,
            "requested" => Self::Requested,
            "completed" => Self::Completed,
            _ => Self::Unknown(text),
        }
    }
}

impl std::fmt::Display for WorkflowStatus {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Queued => "queued",
            Self::InProgress => "in_progress",
            Self::Waiting => "waiting",
            Self::Pending => "pending",
            Self::Requested => "requested",
            Self::Completed => "completed",
            Self::Unknown(text) => text,
        })
    }
}

impl Default for WorkflowStatus {
    fn default() -> Self {
        Self::Unknown(String::new())
    }
}
