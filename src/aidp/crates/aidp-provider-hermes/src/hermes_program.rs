//! The `hermes` executable a launch runs.

use std::path::{Path, PathBuf};

use aidp_agents::AgentError;

use crate::models::constants::hermes_launch::HERMES_BIN_ENV;
use crate::models::constants::hermes_messages::NOT_FOUND_MESSAGE;

/// The executable of `program`: `AIDP_HERMES_BIN` first unless the entry `pinned` its own
/// `program`, else `program`. An absolute `program` is kept, one with a separator is taken from
/// the daemon's directory, a name from `PATH` (`hermes.exe` or a `.cmd` shim on Windows).
pub fn hermes_program(program: &str, pinned: bool) -> Result<PathBuf, AgentError> {
    if let Some(binary) = std::env::var(HERMES_BIN_ENV)
        .ok()
        .filter(|value| !value.is_empty() && !pinned)
    {
        let path = PathBuf::from(&binary);
        if !path.is_absolute() || !path.is_file() {
            return Err(AgentError::Spawn(format!(
                "{HERMES_BIN_ENV}={binary} is not an absolute path to a file"
            )));
        }
        return Ok(path);
    }
    if Path::new(program).is_absolute() {
        return Ok(PathBuf::from(program));
    }
    if program.contains(std::path::is_separator) {
        return Ok(std::env::current_dir()?.join(program));
    }
    aidp_core::program::resolve_program(program)
        .ok_or_else(|| AgentError::Spawn(NOT_FOUND_MESSAGE.to_string()))
}

#[cfg(test)]
#[path = "../tests/unit/hermes_program_tests.rs"]
mod tests;
