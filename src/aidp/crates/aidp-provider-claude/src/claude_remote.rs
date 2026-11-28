//! `claude remote-control`: the command that serves a directory and the URL it announces.

use std::process::Command;

use aidp_agents::AgentError;

use crate::claude_runner::claude_command;
use crate::models::constants::claude_remote::{
    NAME_FLAG, REMOTE_CONTROL_ARG, URL_HOST_MARKER, URL_SCHEME,
};

/// `<program> remote-control --name <name>`, run in `work_dir`.
pub fn remote_control_command(
    program: &str,
    name: &str,
    work_dir: &str,
) -> Result<Command, AgentError> {
    let args = [REMOTE_CONTROL_ARG, NAME_FLAG, name].map(str::to_string);
    claude_command(program, &args, work_dir, &[])
        .map_err(|error| AgentError::Spawn(error.to_string()))
}

/// The first `https://` URL on `https://claude.ai` hosts found in `line`.
pub fn extract_url(line: &str) -> Option<String> {
    let mut rest = line;
    while let Some(start) = rest.find(URL_SCHEME) {
        let candidate = &rest[start..];
        let end = candidate
            .find(|c: char| c.is_whitespace() || c.is_control() || c == '"' || c == '\'')
            .unwrap_or(candidate.len());
        let url = &candidate[..end];
        if url.contains(URL_HOST_MARKER) {
            return Some(url.to_string());
        }
        rest = &candidate[URL_SCHEME.len()..];
    }
    None
}

#[cfg(test)]
#[path = "../tests/unit/claude_remote_tests.rs"]
mod tests;
