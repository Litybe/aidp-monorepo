use serde::Deserialize;
use serde_json::Value;

use crate::models::HermesResult;

/// One JSONL event of `hermes chat --format stream-json`; a type it does not know is `Unknown`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum HermesEvent {
    System {
        #[serde(default)]
        subtype: String,
        #[serde(default)]
        model: Option<String>,
        #[serde(default)]
        session_id: Option<String>,
    },
    Text {
        #[serde(default)]
        text: String,
    },
    ToolUse {
        #[serde(default)]
        name: String,
        #[serde(default)]
        tool_call_id: Option<String>,
        #[serde(default)]
        input: Value,
    },
    ToolResult {
        #[serde(default)]
        name: String,
        #[serde(default)]
        tool_call_id: Option<String>,
        #[serde(default)]
        output: Value,
        #[serde(default)]
        is_error: bool,
    },
    Result(HermesResult),
    #[serde(other)]
    Unknown,
}
