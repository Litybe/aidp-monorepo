//! `claude remote-control`: the command that serves a directory and the URL it announces.

use std::process::Command;

use aidp_agents::AgentError;

use crate::claude_runner::claude_command;
use crate::models::constants::claude_remote::{
    NAME_FLAG, REMOTE_CONTROL_ARG, URL_HOST, URL_SCHEME,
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

/// Whether the host of `url` is `claude.ai` or one of its subdomains.
fn is_claude_url(url: &str) -> bool {
    let rest = url.strip_prefix(URL_SCHEME).unwrap_or(url);
    let authority = rest.split(['/', '?', '#', '\\']).next().unwrap_or(rest);
    let host = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    let host = host.split(':').next().unwrap_or(host).to_ascii_lowercase();
    host.strip_suffix(URL_HOST)
        .is_some_and(|prefix| prefix.is_empty() || prefix.ends_with('.'))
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
        if is_claude_url(url) {
            return Some(url.to_string());
        }
        rest = &candidate[URL_SCHEME.len()..];
    }
    None
}

#[cfg(test)]
#[path = "../tests/unit/claude_remote_tests.rs"]
mod tests;
