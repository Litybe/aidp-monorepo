//! One-shot `claude -p` completion: the prompt on stdin, the reply text read from a file.

use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::process::Stdio;

use aidp_agents::{models::enums::agent_error::AgentError, CompletionRequest};
use aidp_core::bounded_process::finish_within;
use aidp_core::process_runner::spawn_owned;

use crate::claude_runner::claude_command_removing;
use crate::models::constants::claude_oneshot::MODEL_FLAG;
use crate::models::constants::launch_policy::STRICT_MCP_FLAG;

/// Runs `program -p` in `request.work_dir` with no tools and no session, and returns its text reply.
/// `removals` are the variables dropped from the child environment.
pub fn complete(
    program: &str,
    request: &CompletionRequest,
    removals: &[String],
) -> Result<String, AgentError> {
    let arguments = [
        "-p",
        MODEL_FLAG,
        request.model.as_str(),
        "--tools",
        "",
        "--no-session-persistence",
        STRICT_MCP_FLAG,
        "--setting-sources",
        "project",
        "--output-format",
        "text",
    ]
    .map(str::to_string);
    let reply_path = Path::new(&request.work_dir).join("reply.txt");
    let mut command = claude_command_removing(
        program,
        &arguments,
        &request.work_dir,
        &request.env,
        removals,
    )?;
    command
        .stdout(Stdio::from(File::create(&reply_path)?))
        .stderr(Stdio::null());
    let mut child = spawn_owned(&mut command)
        .map_err(|error| AgentError::Spawn(format!("claude not started: {error}")))?;
    if let Some(mut stdin) = child.take_stdin() {
        stdin.write_all(request.prompt.as_bytes())?;
    }
    match finish_within(&mut *child, request.timeout)?.code {
        Some(0) => Ok(std::fs::read_to_string(&reply_path)?),
        Some(code) => Err(AgentError::Spawn(format!("claude exited with {code}"))),
        None => Err(AgentError::Spawn(format!(
            "claude did not answer within {} s",
            request.timeout.as_secs()
        ))),
    }
}
