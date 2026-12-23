//! How a Hermes session is launched and read, for the session shared by the one-prompt CLIs.

use aidp_agents::AgentSpec;
use aidp_provider_stdio::launch::{prompt, with_denied_mcp_note};
use aidp_provider_stdio::{SessionMessages, StdioDialect};

use crate::hermes_launch::{hermes_args, is_hermes_session_id};
use crate::models::constants::hermes_messages::{
    IMAGES_UNSUPPORTED_MESSAGE, INACTIVITY_MESSAGE, NO_SESSION_MESSAGE, PROMPT_WRITE_LOG_MESSAGE,
    SESSION_ID_DROPPED_LOG, STARTUP_SILENCE_MESSAGE, STDERR_LOG_MESSAGE, TURN_RUNNING_MESSAGE,
};
use crate::models::HermesTranslator;

pub(crate) struct HermesDialect;

impl StdioDialect for HermesDialect {
    type Translator = HermesTranslator;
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
