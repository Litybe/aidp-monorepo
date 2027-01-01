//! `flow unity-sync`: puts the project checkout on a ref (the ticket branch by default) with the
//! Editor noise cleared. Always exits 0: `passed` and `error` in the JSON let the flow decide.

use super::{checkout, CommandOutput, Ctx};
use aidp_unity::{sync::sync_project, UnitySyncMode, UnitySyncRequest};

pub(super) fn unity_sync(
    ctx: &Ctx,
    key: &str,
    target_ref: Option<String>,
    base: String,
    refresh_timeout: u64,
) -> anyhow::Result<CommandOutput> {
    let target = match target_ref {
        Some(target) => target,
        None => checkout::ticket_branch(ctx, key)?,
    };
    let mut request = UnitySyncRequest::new(ctx.workspace(), UnitySyncMode::Checkout);
    request.target_ref = Some(target);
    request.base_branch = base;
    request.refresh_timeout_seconds = refresh_timeout;
    let report = sync_project(&*ctx.runner, &request)?;
    Ok(CommandOutput::text(serde_json::to_string(&report)?))
}
