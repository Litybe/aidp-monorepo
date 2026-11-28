use serde::{Deserialize, Serialize};

/// Final status of a pipeline run, as the executor reports it; every status but done and failed
/// escalates the step. A text no variant names is kept in `Other`, so it round-trips verbatim.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub enum PipelineRunStatus {
    Done,
    Failed,
    Orphaned,
    Cancelled,
    Pending,
    Running,
    Paused,
    Skipped,
    WaitingGate,
    InProgress,
    AwaitingGate,
    Other(String),
}

impl PipelineRunStatus {
    /// Every named status, in code order.
    pub const ALL: [PipelineRunStatus; 11] = [
        Self::Done,
        Self::Failed,
        Self::Orphaned,
        Self::Cancelled,
        Self::Pending,
        Self::Running,
        Self::Paused,
        Self::Skipped,
        Self::WaitingGate,
        Self::InProgress,
        Self::AwaitingGate,
    ];

    /// The wire value, identical to the serialized form.
    pub fn as_str(&self) -> &str {
        match self {
            PipelineRunStatus::Done => "done",
            PipelineRunStatus::Failed => "failed",
            PipelineRunStatus::Orphaned => "orphaned",
            PipelineRunStatus::Cancelled => "cancelled",
            PipelineRunStatus::Pending => "pending",
            PipelineRunStatus::Running => "running",
            PipelineRunStatus::Paused => "paused",
            PipelineRunStatus::Skipped => "skipped",
            PipelineRunStatus::WaitingGate => "waiting_gate",
            PipelineRunStatus::InProgress => "in_progress",
            PipelineRunStatus::AwaitingGate => "awaiting_gate",
            PipelineRunStatus::Other(text) => text,
        }
    }

    /// Parses a wire value; `None` when it names no known status.
    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|status| status.as_str() == value)
    }
}

impl From<String> for PipelineRunStatus {
    fn from(value: String) -> Self {
        Self::parse(&value).unwrap_or(Self::Other(value))
    }
}

impl From<PipelineRunStatus> for String {
    fn from(status: PipelineRunStatus) -> Self {
        match status {
            PipelineRunStatus::Other(text) => text,
            known => known.as_str().to_string(),
        }
    }
}
