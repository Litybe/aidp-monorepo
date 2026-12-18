//! `flow unity-refresh`: one compile gate of the Unity editor open on the workspace, printed as JSON.

use super::CommandOutput;
use aidp_unity::refresh::refresh_editor;
use std::path::Path;

pub(super) fn unity_refresh(
    workspace: &Path,
    timeout_seconds: u64,
    wait_multiplier: u32,
) -> anyhow::Result<CommandOutput> {
    let report = refresh_editor(workspace, timeout_seconds, wait_multiplier);
    Ok(CommandOutput::text(serde_json::to_string(&report)?))
}
