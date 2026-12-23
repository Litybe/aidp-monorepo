//! How a Gemini session is launched and read, for the session shared by the one-prompt CLIs.

use aidp_agents::AgentSpec;
use aidp_provider_stdio::launch::prompt;
use aidp_provider_stdio::{SessionMessages, StdioDialect};

use crate::gemini_launch::gemini_args;
use crate::models::constants::gemini_messages::{
    IMAGES_UNSUPPORTED_MESSAGE, INACTIVITY_MESSAGE, NO_SESSION_MESSAGE, PROMPT_WRITE_LOG_MESSAGE,
    SESSION_ID_DROPPED_LOG, STARTUP_SILENCE_MESSAGE, STDERR_LOG_MESSAGE, TURN_RUNNING_MESSAGE,
};
use crate::models::GeminiTranslator;

pub(crate) struct GeminiDialect;

impl StdioDialect for GeminiDialect {
    type Translator = GeminiTranslator;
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
        gemini_args(spec, fixed_args, resume)
    }

    fn input(_spec: &AgentSpec, persona: Option<&str>, message: &str) -> String {
        prompt(persona, message)
    }
}

#[cfg(test)]
#[path = "../tests/unit/gemini_turns_tests.rs"]
mod tests;
