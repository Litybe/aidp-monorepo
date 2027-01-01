//! The executable a launch runs.

use std::path::{Path, PathBuf};

use aidp_agents::models::enums::agent_error::AgentError;

/// The executable of `program`: the variable `override_env` first unless the entry `pinned` its own
/// `program`, else `program`. An absolute `program` is kept, one with a separator is taken from the
/// daemon's directory, a name from `PATH`; `not_found` is the error when it is not there.
pub fn resolve(
    program: &str,
    pinned: bool,
    override_env: &str,
    not_found: &str,
) -> Result<PathBuf, AgentError> {
    if let Some(binary) = std::env::var(override_env)
        .ok()
        .filter(|value| !value.is_empty() && !pinned)
    {
        let path = PathBuf::from(&binary);
        if !path.is_absolute() || !path.is_file() {
            return Err(AgentError::Spawn(format!(
                "{override_env}={binary} is not an absolute path to a file"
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
        .ok_or_else(|| AgentError::Spawn(not_found.to_string()))
}
