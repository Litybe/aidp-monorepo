//! One-shot `claude -p` completion: the prompt on stdin, the reply text read from a file.

use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::process::Stdio;
use std::time::{Duration, Instant};

use aidp_agents::{AgentError, CompletionRequest};

use crate::claude_runner::claude_command_removing;
use crate::models::constants::claude_oneshot::{
    DID_NOT_ANSWER, EXITED_WITH, FLAGS_AFTER_MODEL, MODEL_FLAG, NOT_STARTED, POLL_MS, PROMPT_FLAG,
    REPLY_FILE,
};

/// Runs `program -p` in `request.work_dir` with no tools and no session, and returns its text reply.
/// `removals` are the variables dropped from the child environment.
pub fn complete(
    program: &str,
    request: &CompletionRequest,
    removals: &[String],
) -> Result<String, AgentError> {
    let arguments: Vec<String> = [PROMPT_FLAG, MODEL_FLAG, request.model.as_str()]
        .into_iter()
        .chain(FLAGS_AFTER_MODEL)
        .map(str::to_string)
        .collect();
    let reply_path = Path::new(&request.work_dir).join(REPLY_FILE);
    let mut command = claude_command_removing(
        program,
        &arguments,
        &request.work_dir,
        &request.env,
        removals,
    )
    .map_err(|error| AgentError::Spawn(error.to_string()))?;
    command
        .stdout(Stdio::from(File::create(&reply_path)?))
        .stderr(Stdio::null());
    let mut child = command
        .spawn()
        .map_err(|error| AgentError::Spawn(format!("{NOT_STARTED}: {error}")))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(request.prompt.as_bytes())?;
    }
    let deadline = Instant::now() + request.timeout;
    loop {
        if let Some(status) = child.try_wait()? {
            if !status.success() {
                return Err(AgentError::Spawn(format!("{EXITED_WITH} {status}")));
            }
            return Ok(std::fs::read_to_string(&reply_path)?);
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            return Err(AgentError::Spawn(format!(
                "{DID_NOT_ANSWER} {} s",
                request.timeout.as_secs()
            )));
        }
        std::thread::sleep(Duration::from_millis(POLL_MS));
    }
}
