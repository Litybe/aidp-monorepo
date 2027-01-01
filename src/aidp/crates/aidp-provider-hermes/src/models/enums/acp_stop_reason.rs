use serde::Deserialize;

/// The stop reasons that change how a turn ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AcpStopReason {
    Cancelled,
    Refusal,
    MaxTokens,
}
