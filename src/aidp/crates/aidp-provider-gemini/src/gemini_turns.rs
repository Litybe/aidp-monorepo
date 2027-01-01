//! How a Gemini session is launched and read, for the session shared by the one-prompt CLIs.

use aidp_agents::models::agent_spec::AgentSpec;
use aidp_provider_stdio::launch::prompt;
use aidp_provider_stdio::{SessionMessages, StdioDialect};

use crate::gemini_launch::gemini_args;
use crate::models::constants::gemini_messages::SESSION_MESSAGES;
use crate::models::GeminiTranslator;

pub(crate) struct GeminiDialect;

impl StdioDialect for GeminiDialect {
    type Translator = GeminiTranslator;
    const MESSAGES: SessionMessages = SESSION_MESSAGES;

    fn args(spec: &AgentSpec, fixed_args: &[String], resume: Option<&str>) -> Vec<String> {
        gemini_args(spec, fixed_args, resume)
    }

    fn input(_spec: &AgentSpec, persona: Option<&str>, message: &str) -> String {
        prompt(persona, message)
    }
}

#[cfg(test)]
#[path = "../tests/unit/gemini_turns_tests.rs"]
mod tests;
