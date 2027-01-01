//! The events every one-shot provider words the same way.

use aidp_agents::{AgentEvent, TokenUsage};

use crate::models::constants::child_process::{ERROR_SUBTYPE, MESSAGE_SEPARATOR, SUCCESS_SUBTYPE};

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
                ERROR_SUBTYPE
            } else {
                SUCCESS_SUBTYPE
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
