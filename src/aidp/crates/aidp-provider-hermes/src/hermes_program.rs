//! The `hermes` executable a launch runs.

use std::path::PathBuf;

use aidp_agents::models::enums::agent_error::AgentError;

use crate::models::constants::hermes_messages::NOT_FOUND_MESSAGE;
use aidp_util::env::HERMES_BIN_ENV;

/// The executable of `program`: `AIDP_HERMES_BIN` first unless the entry `pinned` its own `program`.
pub fn hermes_program(program: &str, pinned: bool) -> Result<PathBuf, AgentError> {
    aidp_provider_stdio::program::resolve(program, pinned, HERMES_BIN_ENV, NOT_FOUND_MESSAGE)
}

#[cfg(test)]
#[path = "../tests/unit/hermes_program_tests.rs"]
mod tests;
