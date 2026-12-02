use serde::Deserialize;
use serde_json::Value;

use super::enums::{AntigravityStepState, AntigravityStepType};

/// The `error` object of a failed tool step.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct AntigravityToolError {
    #[serde(default)]
    pub message: String,
}

/// The `tool_info` object of a tool step: its input, then its output or error.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct AntigravityToolInfo {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub parameters: Value,
    #[serde(default)]
    pub output: Option<String>,
    #[serde(default)]
    pub error: Option<AntigravityToolError>,
}

/// The `step_update` object: an assistant text chunk or a tool call and its outcome.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct AntigravityStep {
    pub step_index: u64,
    pub state: AntigravityStepState,
    pub step_type: AntigravityStepType,
    #[serde(default)]
    pub text_delta: Option<String>,
    #[serde(default)]
    pub tool_name: Option<String>,
    #[serde(default)]
    pub tool_info: Option<AntigravityToolInfo>,
}
