//! `aidp unity test`, `ready`, `sync` and `restore`: thin front over the `aidp-unity` crate.

use super::CommandOutput;
use crate::args::unity::{UnityCowOp, UnityOp};
use crate::ctx::Ctx;
use aidp_core::ExitStatus;
use aidp_unity::{
    ensure_ready, run_tests, sync_project, TestRunRequest, UnityReadyRequest, UnitySyncMode,
    UnitySyncRequest,
};

pub fn run(ctx: &Ctx, op: UnityOp) -> anyhow::Result<CommandOutput> {
    match op {
        UnityOp::Test {
            mode,
            platform,
            project,
            editor,
            out,
            known_failures,
            filter,
            timeout,
            max_flaky_reruns,
        } => {
            let mut request =
                TestRunRequest::new(mode, platform, ctx.absolute(&project), ctx.absolute(&out));
            request.editor = editor;
            request.known_failures = known_failures.map(|path| ctx.absolute(&path));
            request.filter = filter;
            request.timeout_seconds = timeout;
            request.max_flaky_reruns = max_flaky_reruns;
            let summary = run_tests(&request)?;
            Ok(verdict(serde_json::to_string(&summary)?, summary.ok))
        }
        UnityOp::Ready {
            project,
            branch,
            editor,
            no_open,
            timeout,
        } => {
            let mut request = UnityReadyRequest::new(ctx.absolute(&project));
            request.branch = branch;
            request.editor = editor;
            request.open_if_closed = !no_open;
            request.timeout_seconds = timeout;
            let report = ensure_ready(&request)?;
            Ok(verdict(serde_json::to_string(&report)?, report.ok))
        }
        UnityOp::Sync {
            project,
            target_ref,
            base,
            refresh_timeout,
        } => {
            let mut request =
                UnitySyncRequest::new(ctx.absolute(&project), UnitySyncMode::Checkout);
            request.target_ref = Some(target_ref);
            request.base_branch = base;
            request.refresh_timeout_seconds = refresh_timeout;
            let report = sync_project(&request)?;
            Ok(verdict(serde_json::to_string(&report)?, report.passed))
        }
        UnityOp::Restore {
            project,
            base,
            refresh_timeout,
        } => {
            let mut request = UnitySyncRequest::new(ctx.absolute(&project), UnitySyncMode::Restore);
            request.base_branch = base;
            request.refresh_timeout_seconds = refresh_timeout;
            let report = sync_project(&request)?;
            Ok(verdict(serde_json::to_string(&report)?, report.passed))
        }
        UnityOp::Cow { op } => run_cow(ctx, op),
    }
}

fn run_cow(ctx: &Ctx, op: UnityCowOp) -> anyhow::Result<CommandOutput> {
    match op {
        UnityCowOp::Doctor {
            project,
            cache_root,
        } => {
            let project = ctx.absolute(&project);
            let cache_root = cache_root.map(|path| ctx.absolute(&path));
            let git_common_dir = aidp_unity::cow::resolve_git_common_dir(&*ctx.runner, &project)?;
            let report = aidp_unity::cow::doctor(
                &*ctx.runner,
                &project,
                &git_common_dir,
                cache_root.as_deref(),
            );
            Ok(verdict(serde_json::to_string(&report)?, report.ok))
        }
        UnityCowOp::Seed {
            project,
            cache_root,
            force,
        } => {
            let project = ctx.absolute(&project);
            let cache_root = cache_root.map(|path| ctx.absolute(&path));
            let git_common_dir = aidp_unity::cow::resolve_git_common_dir(&*ctx.runner, &project)?;
            let report = aidp_unity::cow::seed(
                &*ctx.runner,
                &project,
                &git_common_dir,
                cache_root.as_deref(),
                force,
            )?;
            Ok(verdict(serde_json::to_string(&report)?, report.ok))
        }
        UnityCowOp::Hydrate {
            project,
            cache_root,
            force,
        } => {
            let project = ctx.absolute(&project);
            let cache_root = cache_root.map(|path| ctx.absolute(&path));
            let git_common_dir = aidp_unity::cow::resolve_git_common_dir(&*ctx.runner, &project)?;
            let report = aidp_unity::cow::hydrate(
                &*ctx.runner,
                &project,
                &git_common_dir,
                cache_root.as_deref(),
                force,
            )?;
            Ok(verdict(serde_json::to_string(&report)?, report.ok))
        }
    }
}

/// The JSON on stdout, and exit 1 when the verdict is not ok.
fn verdict(json: String, ok: bool) -> CommandOutput {
    let output = CommandOutput::text(json);
    if ok {
        output
    } else {
        output.with_exit(ExitStatus::Internal)
    }
}
