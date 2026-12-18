//! `aidp unity test` and `aidp unity ready`: thin front over the `aidp-unity` crate.

use super::CommandOutput;
use crate::args::unity::UnityOp;
use crate::ctx::Ctx;
use aidp_core::ExitStatus;
use aidp_unity::{ensure_ready, run_tests, TestRunRequest, UnityReadyRequest};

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
