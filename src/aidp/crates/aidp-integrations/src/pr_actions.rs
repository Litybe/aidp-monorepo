//! Mutating pull request actions, shelling out to `gh`.

use crate::gh::{gh, repo_slug};
use crate::graphql_args::GraphqlArgs;
use crate::models::constants::gh_args::{API_COMMAND, METHOD_FLAG};
use crate::models::constants::pr_policy::NO_REPOSITORY;
use crate::models::enums::branch_fate::BranchFate;
use crate::models::enums::check_policy::CheckPolicy;
use crate::models::enums::thread_action::ThreadAction;
use crate::models::merge_options::MergeOptions;
use crate::models::merge_outcome::MergeOutcome;
use crate::models::pr_view_fields::PrViewFields;
use crate::models::ready_outcome::ReadyOutcome;
use crate::models::thread_result::ThreadResult;
use crate::models::update_outcome::UpdateOutcome;
use crate::pr::{lowercase_enum, pr_status, Gate, GateItemId, Mergeable, PrState};
use crate::IntegrationError;
use aidp_core::domain_error::DomainError;
use serde_json::Value;
use std::time::{Duration, Instant};

const PR_NOT_OPEN: &str = "the pull request is merged or closed";
const SQUASH_DISABLED: &str = "squash disabled on this repository";
const MERGEABLE_TIMEOUT: Duration = Duration::from_secs(60);
const MERGEABLE_INTERVAL: Duration = Duration::from_secs(3);
const MERGEABLE_UNKNOWN: &str =
    "github did not compute `mergeable` after the rebase within the allowed time";
const REBASE_NOT_APPLIED: &str = "github did not apply the rebase within the allowed time";
const CONFLICT_AFTER_REBASE: &str = "the pull request conflicts with its base after the rebase";
const BRANCH_MOVED: &str = "the branch moved since you read it";
const HEAD_MISMATCH_MARKER: &str = "head branch was modified";
const REBASE_CONFLICT_MARKER: &str = "conflict";
// GitHub can still report `mergeable: UNKNOWN` at the gate: only the merge then says so.
const MERGE_CONFLICT_MARKER: &str = "merge conflict";
const ALLOW_SQUASH_KEY: &str = "allow_squash_merge";
const PR_VIEW_FIELDS: &str = "isDraft,state";
const HEAD_VIEW_FIELDS: &str = "headRefOid,mergeable";
const REPLY_MUTATION: &str = "mutation($id:ID!,$body:String!){addPullRequestReviewThreadReply(input:{pullRequestReviewThreadId:$id,body:$body}){comment{id}}}";
const RESOLVE_MUTATION: &str =
    "mutation($id:ID!){resolveReviewThread(input:{threadId:$id}){thread{id}}}";
const UNRESOLVE_MUTATION: &str =
    "mutation($id:ID!){unresolveReviewThread(input:{threadId:$id}){thread{id}}}";

fn slug_of(repo: Option<&str>) -> Result<String, IntegrationError> {
    repo_slug(repo)?.ok_or_else(|| IntegrationError::not_found(NO_REPOSITORY.to_string()))
}

fn view_fields(
    number: &str,
    fields: &str,
    repo: Option<&str>,
) -> Result<PrViewFields, IntegrationError> {
    let text = gh(&["pr", "view", number, "--json", fields], repo)
        .map_err(IntegrationError::upstream_from)?;
    serde_json::from_str(&text).map_err(|error| IntegrationError::upstream(error.to_string()))
}

/// Marks the PR ready, or back to draft with `undo`. No mutation when it
/// already is in the wanted state; merged or closed PRs are refused.
pub fn pr_ready(pr: u64, repo: Option<&str>, undo: bool) -> Result<ReadyOutcome, IntegrationError> {
    let number = pr.to_string();
    let view = view_fields(&number, PR_VIEW_FIELDS, repo)?;
    if view.state != PrState::Open {
        return Err(IntegrationError::conflict(PR_NOT_OPEN.to_string()));
    }
    let draft = view.is_draft;
    if draft == undo {
        return Ok(ReadyOutcome {
            changed: false,
            draft,
        });
    }
    let mut args = vec!["pr", "ready", number.as_str()];
    if undo {
        args.push("--undo");
    }
    gh(&args, repo).map_err(IntegrationError::upstream_from)?;
    Ok(ReadyOutcome {
        changed: true,
        draft: undo,
    })
}

/// Merges like [`pr_merge`], but a conflict with the base is an outcome, not an error:
/// `merged: false`, `conflict: true`, the reason in `detail`.
pub fn pr_merge_reporting_conflict(
    pr: u64,
    repo: Option<&str>,
    expected_head_sha: &str,
    options: MergeOptions,
) -> Result<MergeOutcome, IntegrationError> {
    match pr_merge(pr, repo, expected_head_sha, options) {
        Err(IntegrationError::BaseConflict(reason)) => Ok(MergeOutcome::Conflict {
            detail: vec![reason],
        }),
        other => other,
    }
}

/// Rebases the PR branch onto its base through GitHub, then re-reads the head. A rebase replays
/// each commit and can conflict where the final state does not: the base is then merged instead.
pub fn pr_update_branch(pr: u64, repo: Option<&str>) -> Result<UpdateOutcome, IntegrationError> {
    let number = pr.to_string();
    if let Err(error) = gh(&["pr", "update-branch", &number, "--rebase"], repo) {
        if !error
            .to_string()
            .to_lowercase()
            .contains(REBASE_CONFLICT_MARKER)
        {
            return Err(IntegrationError::upstream_from(error));
        }
        gh(&["pr", "update-branch", &number], repo).map_err(IntegrationError::upstream_from)?;
    }
    let view = view_fields(&number, HEAD_VIEW_FIELDS, repo)?;
    Ok(UpdateOutcome {
        head_sha: view.head_ref_oid,
    })
}

fn squash_allowed(slug: &str) -> Result<bool, IntegrationError> {
    let text = gh(&[API_COMMAND, &format!("repos/{slug}")], None)
        .map_err(IntegrationError::upstream_from)?;
    let value: Value = serde_json::from_str(&text)
        .map_err(|error| IntegrationError::upstream(error.to_string()))?;
    Ok(value
        .get(ALLOW_SQUASH_KEY)
        .and_then(Value::as_bool)
        .unwrap_or(false))
}

fn delete_branch(slug: &str, branch: &str) -> anyhow::Result<()> {
    let path = format!("repos/{slug}/git/refs/heads/{branch}");
    gh(&[API_COMMAND, METHOD_FLAG, "DELETE", &path], None).map(|_| ())
}

/// How long, and how often, to poll GitHub for `mergeable` after a rebase.
#[derive(Debug, Clone, Copy)]
pub struct MergeablePoll {
    pub timeout: Duration,
    pub interval: Duration,
}

impl Default for MergeablePoll {
    fn default() -> Self {
        MergeablePoll {
            timeout: MERGEABLE_TIMEOUT,
            interval: MERGEABLE_INTERVAL,
        }
    }
}

/// GitHub applies `update-branch` asynchronously: right after the call the PR
/// may still report its old head and its old `mergeable`. Polls `read` until the
/// head has left `previous_head` and GitHub knows whether it merges, then
/// returns the rebased head.
pub(crate) fn wait_for_rebased_head(
    poll: MergeablePoll,
    previous_head: &str,
    mut read: impl FnMut() -> Result<(Option<String>, Mergeable), IntegrationError>,
) -> Result<String, IntegrationError> {
    let deadline = Instant::now() + poll.timeout;
    loop {
        let (head, mergeable) = read()?;
        let rebased_head = head.filter(|sha| sha != previous_head);
        let head_moved = rebased_head.is_some();
        if let Some(sha) = rebased_head {
            match mergeable {
                Mergeable::Mergeable => return Ok(sha),
                Mergeable::Conflicting => {
                    return Err(IntegrationError::BaseConflict(
                        CONFLICT_AFTER_REBASE.to_string(),
                    ))
                }
                Mergeable::Unknown => {}
            }
        }
        if Instant::now() >= deadline {
            let reason = if head_moved {
                MERGEABLE_UNKNOWN
            } else {
                REBASE_NOT_APPLIED
            };
            return Err(IntegrationError::conflict(reason.to_string()));
        }
        std::thread::sleep(poll.interval);
    }
}

/// True when the gate is closed by its checks and by nothing else.
fn closed_by_checks_only(gate: &Gate) -> bool {
    let mut failing = gate.items.iter().filter(|item| !item.ok).peekable();
    failing.peek().is_some() && failing.all(|item| item.id == GateItemId::Checks)
}

/// True when the gate is closed by a conflict with the base and by nothing else.
fn closed_by_conflict_only(gate: &Gate) -> bool {
    let mut failing = gate.items.iter().filter(|item| !item.ok).peekable();
    failing.peek().is_some() && failing.all(|item| item.id == GateItemId::NoConflict)
}

/// An update of the branch that even the merge of the base could not apply is a base conflict.
fn update_failure(error: IntegrationError) -> IntegrationError {
    match error {
        IntegrationError::Domain(DomainError::Upstream(message))
            if message.to_lowercase().contains(REBASE_CONFLICT_MARKER) =>
        {
            IntegrationError::BaseConflict(message)
        }
        other => other,
    }
}

/// Squash-merges the PR when its gate is open, pinned to `expected_head_sha`.
/// A branch behind its base is rebased first; the merge then waits (bounded) for
/// GitHub to recompute `mergeable` and is pinned to the rebased head. `Ok` always
/// means merged: a merge that cannot happen is an error, [`IntegrationError::BaseConflict`] when
/// only a conflict with the base stands in the way. [`CheckPolicy::Ignore`] lets the merge go on when
/// only the checks close the gate.
pub fn pr_merge(
    pr: u64,
    repo: Option<&str>,
    expected_head_sha: &str,
    options: MergeOptions,
) -> Result<MergeOutcome, IntegrationError> {
    pr_merge_polling(
        pr,
        repo,
        expected_head_sha,
        options,
        MergeablePoll::default(),
    )
}

pub fn pr_merge_polling(
    pr: u64,
    repo: Option<&str>,
    expected_head_sha: &str,
    options: MergeOptions,
    poll: MergeablePoll,
) -> Result<MergeOutcome, IntegrationError> {
    let status = pr_status(repo, Some(pr), None)?;
    if status.state == PrState::Merged {
        return Ok(MergeOutcome::Merged {
            rebased: false,
            sha: None,
            branch_deleted: false,
            detail: Vec::new(),
        });
    }
    if !status.gate.ok
        && (options.checks == CheckPolicy::Require || !closed_by_checks_only(&status.gate))
    {
        let reason = status.gate.reason.clone().unwrap_or_default();
        if closed_by_conflict_only(&status.gate) {
            return Err(IntegrationError::BaseConflict(reason));
        }
        return Err(IntegrationError::conflict(reason));
    }
    let slug = slug_of(repo)?;
    if !squash_allowed(&slug)? {
        return Err(IntegrationError::conflict(SQUASH_DISABLED.to_string()));
    }
    let number = pr.to_string();
    let mut rebased = false;
    let mut expected_head_sha = expected_head_sha.to_string();
    if status.behind_by.unwrap_or(0) > 0 {
        let previous_head = status
            .head
            .sha
            .clone()
            .unwrap_or_else(|| expected_head_sha.clone());
        pr_update_branch(pr, repo).map_err(update_failure)?;
        rebased = true;
        expected_head_sha = wait_for_rebased_head(poll, &previous_head, || {
            let view = view_fields(&number, HEAD_VIEW_FIELDS, repo)?;
            let mergeable = lowercase_enum(view.mergeable.as_deref()).unwrap_or_default();
            Ok((view.head_ref_oid, mergeable))
        })?;
    }
    let expected_head_sha = expected_head_sha.as_str();
    let title = status.title.clone().unwrap_or_default();
    let subject = format!("{title} (#{pr})");
    let merge = gh(
        &[
            "pr",
            "merge",
            &number,
            "--squash",
            "--match-head-commit",
            expected_head_sha,
            "--subject",
            &subject,
            "--body",
            "",
        ],
        repo,
    );
    if let Err(error) = merge {
        let message = error.to_string();
        if message.to_lowercase().contains(HEAD_MISMATCH_MARKER) {
            return Err(IntegrationError::conflict(BRANCH_MOVED.to_string()));
        }
        if message.to_lowercase().contains(MERGE_CONFLICT_MARKER) {
            return Err(IntegrationError::BaseConflict(message));
        }
        return Err(IntegrationError::upstream(message));
    }
    let mut branch_deleted = false;
    let mut detail = Vec::new();
    if options.branch == BranchFate::Delete {
        match delete_branch(&slug, &status.head.name) {
            Ok(()) => branch_deleted = true,
            Err(error) => detail.push(error.to_string()),
        }
    }
    Ok(MergeOutcome::Merged {
        rebased,
        sha: Some(expected_head_sha.to_string()),
        branch_deleted,
        detail,
    })
}

fn run_mutation(query: &str, thread_id: &str, body: Option<&str>) -> anyhow::Result<()> {
    let mut args = GraphqlArgs::new(query).string("id", thread_id);
    if let Some(text) = body {
        args = args.string("body", text);
    }
    let args = args.into_vec();
    gh(&args.iter().map(String::as_str).collect::<Vec<_>>(), None).map(|_| ())
}

/// Posts a reply on a review thread.
pub fn thread_reply(thread_id: &str, body: &str) -> Result<(), IntegrationError> {
    run_mutation(REPLY_MUTATION, thread_id, Some(body)).map_err(IntegrationError::upstream_from)
}

/// Resolves or reopens each thread in order; a failure on
/// one thread is recorded and the rest still run.
pub fn thread_resolve(ids: &[String], action: ThreadAction) -> Vec<ThreadResult> {
    let query = match action {
        ThreadAction::Reopen => UNRESOLVE_MUTATION,
        ThreadAction::Resolve => RESOLVE_MUTATION,
    };
    ids.iter()
        .map(|id| match run_mutation(query, id, None) {
            Ok(()) => ThreadResult {
                id: id.clone(),
                ok: true,
                error: None,
            },
            Err(error) => ThreadResult {
                id: id.clone(),
                ok: false,
                error: Some(error.to_string()),
            },
        })
        .collect()
}

#[cfg(test)]
#[path = "../tests/unit/pr_actions_tests.rs"]
mod tests;
