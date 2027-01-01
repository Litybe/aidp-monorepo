//! `flow unity-ready`: puts the project checkout on the ticket branch and makes the Unity editor
//! ready (open, idle, compiled) before a test stage. Always exits 0: a blocked editor is reported
//! in the JSON, the flow decides.

use super::{checkout, CommandOutput, Ctx};
use crate::models::unity_ready_skipped::UnityReadySkipped;
use aidp_unity::models::constants::refresh::{MESSAGE_NOT_UNITY_PROJECT, REASON_NOT_UNITY_PROJECT};
use aidp_unity::project::is_unity_project;
use aidp_unity::{ready::ensure_ready, UnityReadyRequest};

pub(super) fn unity_ready(
    ctx: &Ctx,
    key: &str,
    timeout_seconds: u64,
) -> anyhow::Result<CommandOutput> {
    let workspace = ctx.workspace();
    if !is_unity_project(&workspace) {
        return Ok(CommandOutput::text(serde_json::to_string(
            &UnityReadySkipped {
                skipped: true,
                reason: REASON_NOT_UNITY_PROJECT.to_string(),
                message: MESSAGE_NOT_UNITY_PROJECT.to_string(),
            },
        )?));
    }
    let mut request = UnityReadyRequest::new(workspace);
    request.branch = Some(checkout::ticket_branch(ctx, key)?);
    request.timeout_seconds = timeout_seconds;
    let report = ensure_ready(&*ctx.runner, &request)?;
    Ok(CommandOutput::text(serde_json::to_string(&report)?))
}
