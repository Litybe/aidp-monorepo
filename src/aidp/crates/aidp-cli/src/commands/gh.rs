use super::CommandOutput;
use crate::args::common::{DaemonUrl, RepoArg};
use crate::args::gh::Op;
use crate::args_io::read_arg_or_stdin;
use crate::ctx::Ctx;
use crate::models::enums::code_review_arg::CodeReviewArg;
use crate::models::pr_policy_report::PrPolicyReport;
use crate::models::squad_pr_row::SquadPrRow;
use crate::models::squad_prs_envelope::SquadPrsEnvelope;
use crate::models::squad_repos_envelope::SquadReposEnvelope;
use aidp_core::{ExitStatus, Format, TypedExit};
use aidp_flows::models::constants::policy::{TITLE_NO_POLICY, TITLE_POLICY_REFUSED};
use aidp_flows::models::enums::PolicyCheck;
use aidp_flows::models::PolicyDecision;
use aidp_gateway::models::enums::api_status::ApiStatus;
use aidp_gateway::models::gateway_http_error::GatewayHttpError;
use aidp_gateway::models::gateway_unreachable::GatewayUnreachable;
use aidp_gateway::models::pr_fix_request::PrFixRequest;
use aidp_integrations::gh_runner::OsGhRunner;
use aidp_integrations::models::constants::review_post::NO_HEAD_SHA;
use aidp_integrations::models::constants::workflow_run::FALLBACK_DIR;
use aidp_integrations::models::enums::bots_filter::BotsFilter;
use aidp_integrations::models::enums::branch_fate::BranchFate;
use aidp_integrations::models::enums::check_policy::CheckPolicy;
use aidp_integrations::models::enums::comment_kind::CommentKind;
use aidp_integrations::models::enums::review_event::ReviewEvent;
use aidp_integrations::models::enums::thread_action::ThreadAction;
use aidp_integrations::models::merge_options::MergeOptions;
use aidp_integrations::models::pr_created::PrCreated;
use aidp_integrations::models::pr_tests_fetch::PrTestsFetch;
use aidp_integrations::models::resolved_pr::ResolvedPr;
use aidp_integrations::models::review_draft::ReviewDraft;
use aidp_integrations::models::squad_config::SquadConfig;
use aidp_integrations::models::squad_degraded::SquadDegraded;
use aidp_integrations::models::thread_result::ThreadResult;
use aidp_integrations::models::workflow_run_request::WorkflowRunRequest;
use aidp_integrations::{
    gh, github_labels, pr, pr_actions, pr_comments, pr_detail, pr_policy, pr_tests, pr_writes,
    review_post, squad, workflow_run, IntegrationError,
};
use aidp_unity::models::{PrTestRun, PrTestsInput};
use aidp_util::time::SECONDS_PER_MINUTE;
use serde_json::Value;
use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

const NO_FALLBACK_REPOS: &[String] = &[];
const CLASSIFIER_SEPARATOR: char = '=';
const BAD_CLASSIFIER: &str = "--classifier takes NAME=VALUE, got";

/// Maps a daemon failure to its exit status: 401, 403 and 409 are policy refusals.
pub(super) fn daemon_failure(error: anyhow::Error) -> anyhow::Error {
    let message = format!("{error}");
    let status = exit_status_for(&error);
    TypedExit { status, message }.into()
}

/// The exit status of a typed daemon error; any other error is internal.
fn exit_status_for(error: &anyhow::Error) -> ExitStatus {
    if let Some(http_error) = error.downcast_ref::<GatewayHttpError>() {
        return match ApiStatus::from_status(http_error.status) {
            ApiStatus::Unauthorized | ApiStatus::Forbidden | ApiStatus::Conflict => {
                ExitStatus::PolicyRefusal
            }
            ApiStatus::NotFound => ExitStatus::NotFound,
            ApiStatus::BadRequest => ExitStatus::Usage,
            _ => ExitStatus::Internal,
        };
    }
    if error.downcast_ref::<GatewayUnreachable>().is_some() {
        return ExitStatus::UpstreamFailure;
    }
    ExitStatus::Internal
}

fn upstream_failure(message: String) -> anyhow::Error {
    aidp_core::DomainError::Upstream(format!("upstream: {message}")).into()
}

/// The state directory holds the repos cache.
fn squad_repos_output(
    ctx: &Ctx,
    state_dir: &Path,
) -> (SquadConfig, Vec<String>, Vec<SquadDegraded>) {
    let (config, invalid) = squad::load_config_or_degraded();
    let runner = OsGhRunner::new();
    let (repos, mut degraded) = squad::squad_repos(
        &config,
        NO_FALLBACK_REPOS,
        state_dir,
        ctx.clock.as_ref(),
        &runner,
    );
    degraded.splice(0..0, invalid);
    (config, repos, degraded)
}

fn squad_repos_command(ctx: &Ctx) -> anyhow::Result<CommandOutput> {
    let state_dir = aidp_gateway::paths::state_dir()?;
    let (_, repos, degraded) = squad_repos_output(ctx, &state_dir);
    Ok(compact(serde_json::to_value(SquadReposEnvelope {
        repos,
        degraded,
    })?))
}

/// Whether `pr_author` passes the optional `--author` filter, ignoring case.
fn author_matches(filter: Option<&str>, pr_author: &str) -> bool {
    filter.is_none_or(|login| pr_author.eq_ignore_ascii_case(login))
}

fn squad_prs_command(
    ctx: &Ctx,
    repo: Option<String>,
    author: Option<String>,
    bots: BotsFilter,
) -> anyhow::Result<CommandOutput> {
    let runner = OsGhRunner::new();
    let me = squad::me_login(&runner).map_err(|error| upstream_failure(error.to_string()))?;
    let state_dir = aidp_gateway::paths::state_dir()?;
    let (config, mut repos, mut degraded) = squad_repos_output(ctx, &state_dir);
    if let Some(only) = &repo {
        repos.retain(|candidate| candidate.eq_ignore_ascii_case(only));
    }
    let fetched = squad::squad_prs(&repos, &me, &runner, ctx.clock.as_ref(), None);
    degraded.extend(fetched.degraded);
    let marks = aidp_gateway::pr_marks::PrMarks::new(&state_dir).all();
    let prs = fetched
        .prs
        .into_iter()
        .filter(|pr| author_matches(author.as_deref(), &pr.author))
        .filter(|pr| squad::accepts(bots, pr, &config))
        .filter_map(|pr| {
            let mark = marks.get(&squad::pr_key(&pr.repo, pr.number));
            let lanes = squad::classify(&pr, &me, mark);
            if lanes.is_empty() {
                return None;
            }
            Some(SquadPrRow {
                lanes,
                my_review_state: squad::my_review_state(&pr, &me),
                pr,
            })
        })
        .collect();
    Ok(compact(serde_json::to_value(SquadPrsEnvelope {
        fetched_at: fetched.fetched_at,
        me: fetched.me,
        repos: fetched.repos,
        prs,
        degraded,
    })?))
}

/// Thread ids already handed to a run for this PR; empty when nothing is stored.
fn handed_threads(resolved: &ResolvedPr) -> HashSet<String> {
    let (Some(slug), Ok(dir)) = (&resolved.repo, aidp_gateway::paths::state_dir()) else {
        return HashSet::new();
    };
    aidp_gateway::pr_comment_state::load(&dir, slug, resolved.number)
        .handed
        .into_iter()
        .collect()
}

fn review_threads_command(
    pr: Option<&str>,
    repo: Option<&str>,
    include_resolved: bool,
) -> anyhow::Result<CommandOutput> {
    let resolved = gh::pr_resolve_required(pr, repo)?;
    let handed = handed_threads(&resolved);
    let threads = gh::pr_review_threads_of(resolved, repo, include_resolved, &handed)?;
    Ok(compact(serde_json::to_value(threads)?))
}

fn pr_comments_command(pr: u64, repo: Option<&str>) -> anyhow::Result<CommandOutput> {
    let comments = pr_comments::pr_comments(repo, pr, &squad::load_config_or_warn().bot_authors)
        .map_err(|error| upstream_failure(error.to_string()))?;
    Ok(compact(serde_json::to_value(comments)?))
}

/// The assembly input of what GitHub returned; a run is up to date on the head of the PR.
fn pr_tests_input(pr: u64, issues: Vec<u64>, fetch: PrTestsFetch) -> PrTestsInput {
    let run = fetch.run.map(|run| PrTestRun {
        up_to_date: run.head_sha == fetch.head_sha,
        run_id: run.database_id,
        url: run.url,
        status: run.status.to_string(),
        conclusion: run.conclusion.to_string(),
        head_sha: run.head_sha,
    });
    PrTestsInput {
        pr,
        head_sha: fetch.head_sha,
        run,
        reports: fetch.reports,
        logs: fetch.logs,
        issues,
        test_rounds: fetch.test_rounds,
    }
}

/// Head sha given by the caller, else the one GitHub reports for the PR.
fn head_sha_of(given: Option<String>, repo: &str, number: u64) -> anyhow::Result<String> {
    if let Some(sha) = given {
        return Ok(sha);
    }
    let number_text = number.to_string();
    gh::pr_resolve_checked(Some(&number_text), Some(repo))?
        .and_then(|resolved| resolved.head_sha)
        .ok_or_else(|| IntegrationError::not_found(NO_HEAD_SHA.to_string()).into())
}

fn deleted(id: u64) -> anyhow::Result<CommandOutput> {
    Ok(compact(serde_json::to_value(ThreadResult {
        id: id.to_string(),
        ok: true,
        error: None,
    })?))
}

fn review_comment_create_command(
    ctx: &Ctx,
    repo: &str,
    number: u64,
    draft: ReviewDraft,
    head_sha: Option<String>,
) -> anyhow::Result<CommandOutput> {
    let sha = head_sha_of(head_sha, repo, number)?;
    let outcome =
        pr_writes::inline_comment_create(ctx.runner.as_ref(), repo, number, &sha, &draft)?;
    Ok(compact(serde_json::to_value(outcome)?))
}

fn review_submit_command(
    ctx: &Ctx,
    repo: &str,
    number: u64,
    event: ReviewEvent,
    body_file: &str,
    comments_file: &str,
    head_sha: Option<String>,
) -> anyhow::Result<CommandOutput> {
    let body = read_arg_or_stdin(body_file)?;
    let drafts: Vec<ReviewDraft> = serde_json::from_str(&std::fs::read_to_string(comments_file)?)?;
    let sha = head_sha_of(head_sha, repo, number)?;
    let outcome = pr_writes::review_submit(
        ctx.runner.as_ref(),
        repo,
        number,
        &sha,
        event,
        &body,
        &drafts,
    )?;
    Ok(compact(serde_json::to_value(outcome)?))
}

/// Evaluates the policy of the default branch on the PR. A refused policy file is reported in
/// `error`; a review of another commit than the head (`reviewed_sha`) gives no answer.
fn pr_policy_command(
    pr: u64,
    repo: Option<&str>,
    code_review: Option<CodeReviewArg>,
    reviewed_sha: Option<&str>,
    classifiers: &[String],
) -> anyhow::Result<CommandOutput> {
    let mut inputs = pr_policy::pr_policy_inputs(pr, repo)?;
    for entry in classifiers {
        let (name, value) = entry
            .split_once(CLASSIFIER_SEPARATOR)
            .filter(|(name, value)| !name.trim().is_empty() && !value.trim().is_empty())
            .ok_or_else(|| TypedExit {
                status: ExitStatus::Usage,
                message: format!("{BAD_CLASSIFIER} `{entry}`"),
            })?;
        inputs
            .facts
            .classifiers
            .insert(name.trim().to_string(), value.trim().to_string());
    }
    let stale = reviewed_sha.is_some_and(|sha| !sha.trim().eq_ignore_ascii_case(&inputs.head_sha));
    let parsed = inputs
        .policy
        .as_deref()
        .map(aidp_flows::policy::parse_policy);
    let (decision, error) = match parsed {
        None => (
            PolicyDecision::undecided(PolicyCheck::Pass, TITLE_NO_POLICY),
            None,
        ),
        Some(Ok(policy)) => {
            if let Some(answer) = code_review.filter(|_| !stale) {
                inputs.facts.classifiers.insert(
                    policy.reviewer.code_review_check.clone(),
                    answer.answer().to_string(),
                );
            }
            (
                aidp_flows::policy::evaluate(&policy, &inputs.facts, &policy.reviewer),
                None,
            )
        }
        Some(Err(refusal)) => (
            PolicyDecision::undecided(PolicyCheck::Fail, TITLE_POLICY_REFUSED),
            Some(refusal.to_string()),
        ),
    };
    Ok(compact(serde_json::to_value(PrPolicyReport {
        found: inputs.policy.is_some(),
        path: inputs.policy_path,
        head_sha: inputs.head_sha,
        error,
        decision,
    })?))
}

fn compact(value: Value) -> CommandOutput {
    CommandOutput::json(Some(Format::JsonCompact), value)
}

/// Text the command used to write without a final newline of its own.
/// `CommandOutput` adds one, so a single trailing newline is dropped here.
fn unterminated(text: String) -> CommandOutput {
    let body = text.strip_suffix('\n').unwrap_or(&text);
    CommandOutput::text(body)
}

pub fn run(ctx: &Ctx, op: Op) -> anyhow::Result<CommandOutput> {
    Ok(match op {
        Op::PrCreate {
            title,
            body,
            body_file,
            base,
            draft,
        } => {
            let body = match body_file {
                Some(file) => read_arg_or_stdin(&file)?,
                None => body.unwrap_or_default(),
            };
            compact(serde_json::to_value(PrCreated {
                url: gh::pr_create_draft(&title, &body, base.as_deref(), draft)?,
            })?)
        }
        Op::PrReady {
            pr,
            repo: RepoArg { repo },
            undo,
        } => compact(serde_json::to_value(pr_actions::pr_ready(
            pr,
            repo.as_deref(),
            undo,
        )?)?),
        Op::WorkflowRun {
            workflow,
            repo: RepoArg { repo },
            git_ref,
            inputs,
            artifact,
            run_dir,
            timeout_minutes,
            poll_seconds,
        } => compact(serde_json::to_value(workflow_run::workflow_run(
            &WorkflowRunRequest {
                workflow,
                repo,
                git_ref,
                inputs,
                artifact,
                download_root: run_dir.unwrap_or_else(|| std::env::temp_dir().join(FALLBACK_DIR)),
                timeout: Duration::from_secs(timeout_minutes.saturating_mul(SECONDS_PER_MINUTE)),
                poll_interval: Duration::from_secs(poll_seconds),
            },
        )?)?),
        Op::PrUpdateBranch {
            pr,
            repo: RepoArg { repo },
        } => compact(serde_json::to_value(pr_actions::pr_update_branch(
            pr,
            repo.as_deref(),
        )?)?),
        Op::PrMerge {
            pr,
            expected_head_sha,
            repo: RepoArg { repo },
            keep_branch,
            report_conflict,
            ignore_checks,
        } => {
            let merge = if report_conflict {
                pr_actions::pr_merge_reporting_conflict
            } else {
                pr_actions::pr_merge
            };
            let options = MergeOptions {
                branch: if keep_branch {
                    BranchFate::Keep
                } else {
                    BranchFate::Delete
                },
                checks: if ignore_checks {
                    CheckPolicy::Ignore
                } else {
                    CheckPolicy::Require
                },
            };
            compact(serde_json::to_value(merge(
                pr,
                repo.as_deref(),
                &expected_head_sha,
                options,
            )?)?)
        }
        Op::LabelsMigrate {
            repo,
            apply,
            prefix,
        } => {
            let runner = Arc::clone(&ctx.runner);
            let planned = github_labels::plan(runner.as_ref(), &repo, &prefix)?;
            let outcome = if apply {
                github_labels::apply(runner, planned)
            } else {
                planned
            };
            compact(serde_json::to_value(outcome)?)
        }
        Op::ThreadReply {
            thread_id,
            body_file,
        } => {
            let body = read_arg_or_stdin(&body_file)?;
            pr_actions::thread_reply(&thread_id, &body)?;
            compact(serde_json::to_value(ThreadResult {
                id: thread_id,
                ok: true,
                error: None,
            })?)
        }
        Op::PrFix {
            repo,
            number,
            threads,
            points,
            note_file,
            model,
            effort,
            url: DaemonUrl { url },
        } => {
            let note = note_file.as_deref().map(read_arg_or_stdin).transpose()?;
            let request = PrFixRequest {
                repo,
                number,
                threads,
                points,
                note,
                model,
                effort,
            };
            let answer = aidp_gateway::client::pr_fix(&url, &request).map_err(daemon_failure)?;
            compact(answer)
        }
        Op::ThreadResolve {
            thread_ids,
            unresolve,
        } => {
            let results =
                pr_actions::thread_resolve(&thread_ids, ThreadAction::from_unresolve(unresolve));
            let any_failed = results.iter().any(|result| !result.ok);
            let output = compact(serde_json::to_value(results)?);
            if any_failed {
                output.with_exit(ExitStatus::NegativeVerdict)
            } else {
                output
            }
        }
        Op::PrView { pr } => unterminated(gh::pr_view(&pr)?),
        Op::PrDiff { pr } => unterminated(gh::pr_diff(&pr)?),
        Op::PrResolve {
            pr,
            repo: RepoArg { repo },
        } => compact(gh::pr_resolve_or_missing(pr.as_deref(), repo.as_deref())?),
        Op::PrChecks {
            pr,
            repo: RepoArg { repo },
            watch,
            timeout_minutes,
            poll_seconds,
        } => compact(serde_json::to_value(if watch {
            gh::pr_checks_watch(
                pr.as_deref(),
                repo.as_deref(),
                Duration::from_secs(timeout_minutes.saturating_mul(SECONDS_PER_MINUTE)),
                Duration::from_secs(poll_seconds),
            )?
        } else {
            gh::pr_checks(pr.as_deref(), repo.as_deref())?
        })?),
        Op::PrTests {
            pr,
            repo: RepoArg { repo },
            issues,
            workflow,
        } => {
            let fetch = pr_tests::pr_tests(pr, repo.as_deref(), &workflow)?;
            let report = aidp_unity::pr_tests::assemble(pr_tests_input(pr, issues, fetch))?;
            compact(serde_json::to_value(report)?)
        }
        Op::PrStatus {
            pr: number,
            repo: RepoArg { repo },
        } => compact(serde_json::to_value(pr::pr_status(
            repo.as_deref(),
            number,
            None,
        )?)?),
        Op::PrPolicy {
            pr,
            repo: RepoArg { repo },
            code_review,
            reviewed_sha,
            classifiers,
        } => pr_policy_command(
            pr,
            repo.as_deref(),
            code_review,
            reviewed_sha.as_deref(),
            &classifiers,
        )?,
        Op::SquadRepos => squad_repos_command(ctx)?,
        Op::SquadPrs { repo, author, bots } => squad_prs_command(ctx, repo, author, bots)?,
        Op::PrReviewThreads {
            pr,
            repo: RepoArg { repo },
            all,
        } => review_threads_command(pr.as_deref(), repo.as_deref(), all)?,
        Op::PrComments {
            pr,
            repo: RepoArg { repo },
        } => pr_comments_command(pr, repo.as_deref())?,
        Op::PrDetail { repo, number } => compact(serde_json::to_value(pr_detail::pr_detail(
            ctx.runner.as_ref(),
            &repo,
            number,
            &squad::load_config_or_warn().bot_authors,
        )?)?),
        Op::PrFiles {
            repo,
            number,
            page,
            per_page,
        } => compact(serde_json::to_value(pr_detail::pr_files(
            ctx.runner.as_ref(),
            &repo,
            number,
            page,
            per_page,
        )?)?),
        Op::PrFileDiff { repo, number, path } => unterminated(pr_detail::pr_file_diff(
            ctx.runner.as_ref(),
            &repo,
            number,
            &path,
        )?),
        Op::CommentCreate {
            repo,
            number,
            body_file,
        } => compact(serde_json::to_value(pr_writes::comment_create(
            ctx.runner.as_ref(),
            &repo,
            number,
            &read_arg_or_stdin(&body_file)?,
        )?)?),
        Op::CommentEdit {
            repo,
            id,
            body_file,
        } => compact(serde_json::to_value(pr_writes::comment_edit(
            ctx.runner.as_ref(),
            &repo,
            CommentKind::Conversation,
            id,
            &read_arg_or_stdin(&body_file)?,
        )?)?),
        Op::CommentDelete { repo, id } => {
            pr_writes::comment_delete(ctx.runner.as_ref(), &repo, CommentKind::Conversation, id)?;
            deleted(id)?
        }
        Op::ReviewCommentCreate {
            repo,
            number,
            path,
            line,
            side,
            start_line,
            start_side,
            head_sha,
            body_file,
        } => {
            let draft = ReviewDraft {
                id: String::new(),
                path,
                line,
                side,
                start_line,
                start_side,
                body: read_arg_or_stdin(&body_file)?,
            };
            review_comment_create_command(ctx, &repo, number, draft, head_sha)?
        }
        Op::ReviewCommentEdit {
            repo,
            id,
            body_file,
        } => compact(serde_json::to_value(pr_writes::comment_edit(
            ctx.runner.as_ref(),
            &repo,
            CommentKind::Review,
            id,
            &read_arg_or_stdin(&body_file)?,
        )?)?),
        Op::ReviewCommentDelete { repo, id } => {
            pr_writes::comment_delete(ctx.runner.as_ref(), &repo, CommentKind::Review, id)?;
            deleted(id)?
        }
        Op::ReviewSubmit {
            repo,
            number,
            event,
            body_file,
            comments_file,
            head_sha,
        } => review_submit_command(
            ctx,
            &repo,
            number,
            event,
            &body_file,
            &comments_file,
            head_sha,
        )?,
        Op::ReviewPost {
            repo,
            number,
            findings,
            pass,
            run,
        } => compact(serde_json::to_value(review_post::review_post(
            ctx.runner.as_ref(),
            &repo,
            number,
            &findings,
            pass,
            &run,
        )?)?),
        Op::ThreadReopen {
            thread_id,
            body_file,
        } => compact(serde_json::to_value(review_post::thread_reopen(
            &thread_id,
            &read_arg_or_stdin(&body_file)?,
        )?)?),
    })
}

#[cfg(test)]
#[path = "../../tests/unit/gh_tests.rs"]
mod tests;
