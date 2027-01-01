use serde::Deserialize;
use serde_json::Value;

use crate::models::acp_chunk::AcpChunk;
use crate::models::acp_tool_call::AcpToolCall;

/// The `update` of a `session/update` notification.
#[derive(Debug, Deserialize)]
#[serde(tag = "sessionUpdate", rename_all = "snake_case")]
pub enum AcpSessionUpdate {
    AgentMessageChunk(AcpChunk),
    AgentThoughtChunk(AcpChunk),
    ToolCall(AcpToolCall),
    ToolCallUpdate(AcpToolCall),
    UsageUpdate {
        #[serde(default, deserialize_with = "crate::lenient::field")]
        used: Option<u64>,
        #[serde(default, deserialize_with = "crate::lenient::field")]
        size: Option<u64>,
    },
    AvailableCommandsUpdate {
        #[serde(default, rename = "availableCommands")]
        available_commands: Value,
    },
    Plan {
        #[serde(default, deserialize_with = "crate::lenient::field")]
        entries: Vec<Value>,
    },
    CurrentModeUpdate {
        #[serde(
            default,
            rename = "currentModeId",
            deserialize_with = "crate::lenient::field"
        )]
        current_mode_id: Option<String>,
    },
    ConfigOptionUpdate {
        #[serde(default, rename = "configOptions")]
        config_options: Value,
    },
    #[serde(other)]
    Other,
}
