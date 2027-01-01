//! The `gemini` executable a launch runs.

use aidp_util::env::GEMINI_BIN_ENV;
use std::path::PathBuf;

use aidp_agents::models::enums::agent_error::AgentError;

use crate::models::constants::gemini_messages::NOT_FOUND_MESSAGE;

/// The executable of `program`: `AIDP_GEMINI_BIN` first unless the entry `pinned` its own `program`.
pub fn gemini_program(program: &str, pinned: bool) -> Result<PathBuf, AgentError> {
    aidp_provider_stdio::program::resolve(program, pinned, GEMINI_BIN_ENV, NOT_FOUND_MESSAGE)
}

#[cfg(test)]
#[path = "../tests/unit/gemini_program_tests.rs"]
mod tests;
