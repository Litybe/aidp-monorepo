//! The `antigravity` executable a launch runs.

use aidp_util::env::ANTIGRAVITY_BIN_ENV;
use std::path::PathBuf;

use aidp_agents::models::enums::agent_error::AgentError;

use crate::models::constants::antigravity_messages::NOT_FOUND_MESSAGE;

/// The executable of `program`: `AIDP_ANTIGRAVITY_BIN` first unless the entry `pinned` its own `program`.
pub fn antigravity_program(program: &str, pinned: bool) -> Result<PathBuf, AgentError> {
    aidp_provider_stdio::program::resolve(program, pinned, ANTIGRAVITY_BIN_ENV, NOT_FOUND_MESSAGE)
}

#[cfg(test)]
#[path = "../tests/unit/antigravity_program_tests.rs"]
mod tests;
