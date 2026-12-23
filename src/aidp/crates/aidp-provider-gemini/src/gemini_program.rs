//! The `gemini` executable a launch runs.

use std::path::PathBuf;

use aidp_agents::AgentError;

use crate::models::constants::gemini_launch::GEMINI_BIN_ENV;
use crate::models::constants::gemini_messages::NOT_FOUND_MESSAGE;

/// The executable of `program`: `AIDP_GEMINI_BIN` first unless the entry `pinned` its own `program`.
pub fn gemini_program(program: &str, pinned: bool) -> Result<PathBuf, AgentError> {
    aidp_provider_stdio::program::resolve(program, pinned, GEMINI_BIN_ENV, NOT_FOUND_MESSAGE)
}

#[cfg(test)]
#[path = "../tests/unit/gemini_program_tests.rs"]
mod tests;
