use crate::args::skill_rules::SkillRulesOp;
use crate::ctx::Ctx;
use crate::models::command_output::CommandOutput;
use aidp_core::models::constants::git;
use aidp_core::tool_client::ToolClient;
use std::path::Path;

const MERGE_BASE_ARGS: [&str; 1] = [git::MERGE_BASE];
const DIFF_ARGS: [&str; 3] = [git::DIFF, "--unified=0", "--no-color"];
const EMPTY_RUN_ID: &str = "";

/// `aidp skill-rules check`: writes the findings.json of the rule scan to `--out`.
pub fn run(ctx: &Ctx, op: SkillRulesOp) -> anyhow::Result<CommandOutput> {
    match op {
        SkillRulesOp::Check {
            base,
            skill,
            repo,
            diff_file,
            out,
            run_id,
        } => {
            let diff = match diff_file {
                Some(path) => std::fs::read_to_string(&path)
                    .map_err(|error| anyhow::anyhow!("read {}: {error}", path.display()))?,
                None => git_diff(ctx, repo.as_deref().unwrap_or(&ctx.cwd), &base)?,
            };
            let violations = aidp_core::skill_rules::scan_diff(&diff, &skill);
            let findings = aidp_core::skill_rules::to_findings(
                &violations,
                run_id.as_deref().unwrap_or(EMPTY_RUN_ID),
                &ctx.clock.now_rfc3339(),
            );
            write_findings(&out, &findings)?;
            Ok(CommandOutput::text(out.display().to_string()))
        }
    }
}

/// Runs git in `repo` and returns its stdout, failing on a non-zero exit.
fn git_output(ctx: &Ctx, repo: &Path, args: &[&str]) -> anyhow::Result<String> {
    Ok(ToolClient::git(ctx.runner.as_ref(), repo).raw(args)?)
}

/// The unified diff from the merge-base of `base` and HEAD to the working tree.
fn git_diff(ctx: &Ctx, repo: &Path, base: &str) -> anyhow::Result<String> {
    let mut merge_base_args: Vec<&str> = MERGE_BASE_ARGS.to_vec();
    merge_base_args.extend([base, git::HEAD_REF]);
    let merge_base = git_output(ctx, repo, &merge_base_args)?;
    let mut diff_args: Vec<&str> = DIFF_ARGS.to_vec();
    diff_args.push(merge_base.trim());
    git_output(ctx, repo, &diff_args)
}

fn write_findings(out: &Path, findings: &aidp_core::findings::Findings) -> anyhow::Result<()> {
    let text = serde_json::to_string_pretty(findings)?;
    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent)?;
    }
    aidp_util::fs::write_atomic(out, text.as_bytes())
        .map_err(|error| anyhow::anyhow!("write {}: {error}", out.display()))
}
