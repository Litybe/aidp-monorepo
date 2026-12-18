//! `flow unity-focus`: brings the Unity editor open on the workspace to the foreground, printed as JSON.

use super::CommandOutput;
use aidp_unity::focus::focus_editor;
use std::path::Path;

pub(super) fn unity_focus(workspace: &Path) -> anyhow::Result<CommandOutput> {
    Ok(CommandOutput::text(serde_json::to_string(&focus_editor(
        workspace,
    ))?))
}
