//! The `antigravity` executable a launch runs.

use std::path::PathBuf;

use aidp_agents::AgentError;

use crate::models::constants::antigravity_launch::ANTIGRAVITY_BIN_ENV;
use crate::models::constants::antigravity_messages::NOT_FOUND_MESSAGE;

/// The executable of `program`: `AIDP_ANTIGRAVITY_BIN` first unless the entry `pinned` its own `program`.
pub fn antigravity_program(program: &str, pinned: bool) -> Result<PathBuf, AgentError> {
    aidp_provider_stdio::program::resolve(program, pinned, ANTIGRAVITY_BIN_ENV, NOT_FOUND_MESSAGE)
}

#[cfg(test)]
#[path = "../tests/unit/antigravity_program_tests.rs"]
mod tests;
