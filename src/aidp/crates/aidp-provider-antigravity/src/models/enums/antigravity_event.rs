use serde::Deserialize;

use crate::models::{AntigravityInit, AntigravityResult, AntigravityStep};

/// One JSONL event of `agy --output-format stream-json`; a type it does not know is `Unknown`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum AntigravityEvent {
    Init {
        #[serde(default)]
        conversation_id: Option<String>,
        #[serde(default)]
        init: AntigravityInit,
    },
    StepUpdate {
        step_update: AntigravityStep,
    },
    Result {
        result: AntigravityResult,
    },
    #[serde(other)]
    Unknown,
}
