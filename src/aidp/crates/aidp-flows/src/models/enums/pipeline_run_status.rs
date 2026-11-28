use serde::{Deserialize, Serialize};

/// Final status of a pipeline run, as the executor reports it; a run that stops short of done,
/// failed or cancelled (pending, running, paused) escalates the step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PipelineRunStatus {
    Done,
    Failed,
    Orphaned,
    Cancelled,
    Pending,
    Running,
    Paused,
}

impl PipelineRunStatus {
    /// Every status, in code order.
    pub const ALL: [PipelineRunStatus; 7] = [
        Self::Done,
        Self::Failed,
        Self::Orphaned,
        Self::Cancelled,
        Self::Pending,
        Self::Running,
        Self::Paused,
    ];

    /// The wire value, identical to the serialized form.
    pub fn as_str(self) -> &'static str {
        match self {
            PipelineRunStatus::Done => "done",
            PipelineRunStatus::Failed => "failed",
            PipelineRunStatus::Orphaned => "orphaned",
            PipelineRunStatus::Cancelled => "cancelled",
            PipelineRunStatus::Pending => "pending",
            PipelineRunStatus::Running => "running",
            PipelineRunStatus::Paused => "paused",
        }
    }

    /// Parses a wire value; `None` when it names no known status.
    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|status| status.as_str() == value)
    }
}
