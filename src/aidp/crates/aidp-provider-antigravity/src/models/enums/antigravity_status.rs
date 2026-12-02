use serde::Deserialize;

/// The `status` of a `result` event of the Antigravity CLI; anything but `SUCCESS` is a failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AntigravityStatus {
    Success,
    #[serde(other)]
    Failed,
}
