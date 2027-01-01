//! `flow unity-restore`: gives the project checkout back to the base branch with the Editor noise
//! cleared. Always exits 0: `passed` and `error` in the JSON let the flow decide.

use super::{CommandOutput, Ctx};
use aidp_unity::{sync::sync_project, UnitySyncMode, UnitySyncRequest};

pub(super) fn unity_restore(
    ctx: &Ctx,
    base: String,
    refresh_timeout: u64,
) -> anyhow::Result<CommandOutput> {
    let mut request = UnitySyncRequest::new(ctx.workspace(), UnitySyncMode::Restore);
    request.base_branch = base;
    request.refresh_timeout_seconds = refresh_timeout;
    let report = sync_project(&*ctx.runner, &request)?;
    Ok(CommandOutput::text(serde_json::to_string(&report)?))
}
