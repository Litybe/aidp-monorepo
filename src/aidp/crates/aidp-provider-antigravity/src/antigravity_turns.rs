//! How a Antigravity session is launched and read, for the session shared by the one-prompt CLIs.

use aidp_agents::AgentSpec;
use aidp_provider_stdio::launch::with_denied_mcp_note;
use aidp_provider_stdio::{SessionMessages, StdioDialect};

use crate::antigravity_launch::{antigravity_args, antigravity_prompt};
use crate::models::constants::antigravity_messages::{
    IMAGES_UNSUPPORTED_MESSAGE, INACTIVITY_MESSAGE, NO_SESSION_MESSAGE, PROMPT_WRITE_LOG_MESSAGE,
    SESSION_ID_DROPPED_LOG, STARTUP_SILENCE_MESSAGE, STDERR_LOG_MESSAGE, TURN_RUNNING_MESSAGE,
};
use crate::models::AntigravityTranslator;

pub(crate) struct AntigravityDialect;

impl StdioDialect for AntigravityDialect {
    type Translator = AntigravityTranslator;
    const MESSAGES: SessionMessages = SessionMessages {
        images_unsupported: IMAGES_UNSUPPORTED_MESSAGE,
        inactivity: INACTIVITY_MESSAGE,
        no_session: NO_SESSION_MESSAGE,
        prompt_write_log: PROMPT_WRITE_LOG_MESSAGE,
        session_id_dropped: SESSION_ID_DROPPED_LOG,
        startup_silence: STARTUP_SILENCE_MESSAGE,
        stderr_log: STDERR_LOG_MESSAGE,
        turn_running: TURN_RUNNING_MESSAGE,
    };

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
