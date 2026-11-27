use serde::Deserialize;
use serde_json::Value;

use super::gemini_role::GeminiRole;
use super::gemini_severity::GeminiSeverity;
use super::gemini_status::GeminiStatus;
use crate::models::gemini_error::GeminiError;
use crate::models::gemini_stats::GeminiStats;

/// One JSONL event of `gemini --output-format stream-json`; a type it does not know is `Unknown`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum GeminiEvent {
    Init {
        #[serde(default)]
        session_id: Option<String>,
        #[serde(default)]
        model: Option<String>,
    },
    Message {
        role: GeminiRole,
        #[serde(default)]
        content: String,
    },
    ToolUse {
        tool_name: String,
        tool_id: String,
        #[serde(default)]
        parameters: Value,
    },
    ToolResult {
        tool_id: String,
        status: GeminiStatus,
        #[serde(default)]
        output: Option<String>,
        #[serde(default)]
        error: Option<GeminiError>,
    },
    Error {
        severity: GeminiSeverity,
        #[serde(default)]
        message: String,
    },
    Result {
        status: GeminiStatus,
        #[serde(default)]
        error: Option<GeminiError>,
        #[serde(default)]
        stats: Option<GeminiStats>,
    },
    #[serde(other)]
    Unknown,
}
