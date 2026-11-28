//! The probe that tells whether `claude` is logged in.

use aidp_agents::ProbeCommand;

use crate::claude_provider::CLAUDE_PROGRAM;
use crate::models::constants::claude_workspace::AUTH_ARGS;
use crate::models::constants::process::CLAUDE_BIN_ENV;

/// The `claude` program to probe: a non-blank `AIDP_CLAUDE_BIN` value, else `claude`.
fn claude_program(configured: Option<&str>) -> String {
    configured
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(CLAUDE_PROGRAM)
        .to_string()
}

/// `claude auth status`, run from `AIDP_CLAUDE_BIN` when it is set.
pub fn login_probe_command() -> ProbeCommand {
    let configured = std::env::var(CLAUDE_BIN_ENV).ok();
    ProbeCommand {
        program: claude_program(configured.as_deref()),
        args: AUTH_ARGS.map(str::to_string).to_vec(),
    }
}

#[cfg(test)]
#[path = "../tests/unit/claude_login_tests.rs"]
mod tests;
