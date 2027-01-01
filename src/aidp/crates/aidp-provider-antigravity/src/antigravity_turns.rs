//! How a Antigravity session is launched and read, for the session shared by the one-prompt CLIs.

use aidp_agents::models::agent_spec::AgentSpec;
use aidp_provider_stdio::launch::with_denied_mcp_note;
use aidp_provider_stdio::{SessionMessages, StdioDialect};

use crate::antigravity_launch::{antigravity_args, antigravity_prompt};
use crate::models::constants::antigravity_messages::SESSION_MESSAGES;
use crate::models::AntigravityTranslator;

pub(crate) struct AntigravityDialect;

impl StdioDialect for AntigravityDialect {
    type Translator = AntigravityTranslator;
    const MESSAGES: SessionMessages = SESSION_MESSAGES;

    fn args(spec: &AgentSpec, fixed_args: &[String], resume: Option<&str>) -> Vec<String> {
        antigravity_args(spec, fixed_args, resume)
    }

    fn input(spec: &AgentSpec, persona: Option<&str>, message: &str) -> String {
        antigravity_prompt(persona, &with_denied_mcp_note(spec, message))
    }
}

#[cfg(test)]
#[path = "../tests/unit/antigravity_turns_tests.rs"]
mod tests;
