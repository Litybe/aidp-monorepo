//! The `hermes` executable a launch runs.

use std::path::PathBuf;

use aidp_agents::AgentError;

use crate::models::constants::hermes_launch::HERMES_BIN_ENV;
use crate::models::constants::hermes_messages::NOT_FOUND_MESSAGE;

/// The executable of `program`: `AIDP_HERMES_BIN` first unless the entry `pinned` its own `program`.
pub fn hermes_program(program: &str, pinned: bool) -> Result<PathBuf, AgentError> {
    aidp_provider_stdio::program::resolve(program, pinned, HERMES_BIN_ENV, NOT_FOUND_MESSAGE)
}

#[cfg(test)]
#[path = "../tests/unit/hermes_program_tests.rs"]
mod tests;
