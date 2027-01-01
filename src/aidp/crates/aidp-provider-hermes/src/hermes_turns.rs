//! How a Hermes session is launched and read, for the session shared by the one-prompt CLIs.

use aidp_agents::models::agent_spec::AgentSpec;
use aidp_provider_stdio::launch::{prompt, with_denied_mcp_note};
use aidp_provider_stdio::{SessionMessages, StdioDialect};

use crate::hermes_launch::{hermes_args, is_hermes_session_id};
use crate::models::constants::hermes_messages::SESSION_MESSAGES;
use crate::models::HermesTranslator;

pub(crate) struct HermesDialect;

impl StdioDialect for HermesDialect {
    type Translator = HermesTranslator;
    const MESSAGES: SessionMessages = SESSION_MESSAGES;

    fn args(spec: &AgentSpec, fixed_args: &[String], resume: Option<&str>) -> Vec<String> {
        hermes_args(spec, fixed_args, resume)
    }

    fn input(spec: &AgentSpec, persona: Option<&str>, message: &str) -> String {
        prompt(persona, &with_denied_mcp_note(spec, message))
    }

    fn accepts_session_id(id: &str) -> bool {
        is_hermes_session_id(id)
    }
}

#[cfg(test)]
#[path = "../tests/unit/hermes_turns_tests.rs"]
mod tests;
