//! The events every one-shot provider words the same way.

use aidp_agents::models::enums::turn_subtype::TurnSubtype;
use aidp_agents::{models::token_usage::TokenUsage, AgentEvent};

use crate::models::constants::child_process::MESSAGE_SEPARATOR;

/// The end of a turn the CLI reported or its process imposed; no provider here prices it.
pub fn turn_ended(
    result: String,
    failed: bool,
    usage: Option<TokenUsage>,
    duration_ms: Option<u64>,
) -> AgentEvent {
    AgentEvent::TurnEnded {
        is_error: failed,
        subtype: Some(
            if failed {
                TurnSubtype::Error.as_str()
            } else {
                TurnSubtype::Success.as_str()
            }
            .to_string(),
        ),
        result,
        cost_usd: None,
        usage,
        duration_ms,
    }
}

/// `head`, followed by the end of stderr when there is one.
pub fn with_detail(mut head: String, stderr_tail: &str) -> String {
    let detail = stderr_tail.trim();
    if !detail.is_empty() {
        head.push_str(MESSAGE_SEPARATOR);
        head.push_str(detail);
    }
    head
}
