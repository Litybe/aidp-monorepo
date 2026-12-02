use serde::Deserialize;

/// The `state` of a `step_update` event of the Antigravity CLI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AntigravityStepState {
    Active,
    Done,
    Error,
    #[serde(other)]
    Unknown,
}
