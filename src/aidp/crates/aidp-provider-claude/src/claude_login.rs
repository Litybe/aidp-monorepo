//! The probe that tells whether `claude` is logged in.

use aidp_agents::ProbeCommand;

use crate::claude_runner::claude_program;
use crate::models::constants::claude_workspace::AUTH_ARGS;

/// `<program> auth status`, run from `AIDP_CLAUDE_BIN` when it is set.
pub fn login_probe_command(program: &str) -> ProbeCommand {
    ProbeCommand {
        program: claude_program(program).map_or_else(
            |_| program.to_string(),
            |path| path.to_string_lossy().to_string(),
        ),
        args: AUTH_ARGS.map(str::to_string).to_vec(),
    }
}

#[cfg(test)]
#[path = "../tests/unit/claude_login_tests.rs"]
mod tests;
