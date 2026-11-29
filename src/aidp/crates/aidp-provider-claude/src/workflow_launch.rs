//! The `Workflow` tool's launch message, parsed into the run it started.

use std::path::PathBuf;

const LAUNCH_MARKER: &str = "Workflow launched in background";
const TRANSCRIPT_DIR_PREFIX: &str = "Transcript dir:";
const RUN_ID_PREFIX: &str = "Run ID:";

/// The run id and transcript dir of a `Workflow` tool result, or `None` without the launch marker
/// or a transcript dir. A missing `Run ID:` falls back to the last component of the transcript dir.
pub fn parse_workflow_launch(content: &str) -> Option<(String, PathBuf)> {
    if !content.contains(LAUNCH_MARKER) {
        return None;
    }

    let mut transcript_dir: Option<String> = None;
    let mut run_id: Option<String> = None;
    for line in content.lines() {
        if let Some(rest) = line.strip_prefix(TRANSCRIPT_DIR_PREFIX) {
            transcript_dir = Some(rest.trim().to_string());
        } else if let Some(rest) = line.strip_prefix(RUN_ID_PREFIX) {
            run_id = Some(rest.trim().to_string());
        }
    }

    let transcript_dir = transcript_dir.filter(|s| !s.is_empty())?;
    let run_id = match run_id {
        Some(id) if !id.is_empty() => id,
        _ => last_path_component(&transcript_dir),
    };

    Some((run_id, PathBuf::from(transcript_dir)))
}

fn last_path_component(path: &str) -> String {
    path.rsplit(['\\', '/'])
        .find(|s| !s.is_empty())
        .unwrap_or(path)
        .to_string()
}

#[cfg(test)]
#[path = "../tests/unit/workflow_launch_tests.rs"]
mod tests;
