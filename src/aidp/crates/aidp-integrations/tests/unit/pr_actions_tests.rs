use super::*;
use crate::gh::{install_runner, GhRunnerGuard};
use aidp_core::DomainError;
use aidp_testkit::scripted_runner::ScriptedRunner;
use serde_json::json;
use std::sync::{Mutex, MutexGuard};

const VIEW_DRAFT: &str = include_str!("../../src/tests/units/fixtures/pr_actions_view.json");
const REPO_ALLOWS_SQUASH: &str =
    include_str!("../../src/tests/units/fixtures/pr_actions_repo.json");
const REPO_DENIES_SQUASH: &str = r#"{"allow_squash_merge":false,"allow_merge_commit":true}"#;
const GRAPHQL_OPEN: &str =
    include_str!("../../src/tests/units/fixtures/pr/graphql_open_pending.json");
const RULES_NONE: &str = include_str!("../../src/tests/units/fixtures/pr/rules_none.json");

const REPO: &str = "o/r";
const PR_NUMBER: u64 = 123;
const HEAD_SHA: &str = "abc123";
const HEAD_BRANCH: &str = "feat/X-1";
const REBASED_SHA: &str = "def456";
const CHECKS_PATH: &str =
    "/repository/pullRequest/commits/nodes/0/commit/statusCheckRollup/contexts/nodes";
const THREADS_PATH: &str = "/repository/pullRequest/reviewThreads/nodes";

const NEEDLE_COMPARE: &str = "/compare/";
const NEEDLE_RULES: &str = "/rules/branches/";
const NEEDLE_GRAPHQL: &str = "graphql";
const NEEDLE_UPDATE: &str = "update-branch";
const NEEDLE_VIEW: &str = "pr view";
const NEEDLE_READY: &str = "pr ready";
const NEEDLE_MERGE: &str = "pr merge";
const NEEDLE_DELETE: &str = "DELETE";
const NEEDLE_REPO: &str = "api repos/o/r";
const MERGEABLE_VALUE: &str = "\"MERGEABLE\"";
const CONFLICTING_VALUE: &str = "\"CONFLICTING\"";
const REBASE_FLAG: &str = "--rebase";
const UPDATE_CONFLICT_ERROR: &str =
    "GraphQL: merge conflict between base and head (updatePullRequestBranch)";

const MERGE_CONFLICT_ERROR: &str = "GraphQL: Pull Request has merge conflicts (mergePullRequest)";

static RUNNER_LOCK: Mutex<()> = Mutex::new(());

#[derive(Clone)]
struct Rule {
    needle: &'static str,
    stdout: String,
    stderr: &'static str,
    code: i32,
}

fn answer(needle: &'static str, stdout: &str) -> Rule {
    Rule {
        needle,
        stdout: stdout.to_string(),
        stderr: "",
        code: 0,
    }
}

fn failure(needle: &'static str, stderr: &'static str) -> Rule {
    Rule {
        needle,
        stdout: String::new(),
        stderr,
        code: 1,
    }
}

/// An in-memory `gh`, installed for the lifetime of the value.
struct FakeGh {
    script: ScriptedRunner,
    _runner: GhRunnerGuard,
    _lock: MutexGuard<'static, ()>,
}

impl FakeGh {
    fn install(rules: &[Rule]) -> Self {
        let lock = RUNNER_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let script = ScriptedRunner::new().strict();
        for rule in rules {
            script.add(rule.needle, rule.code, &rule.stdout, rule.stderr);
        }
        FakeGh {
            _runner: install_runner(script.runner()),
            script,
            _lock: lock,
        }
    }

    fn calls(&self) -> Vec<String> {
        self.script.calls()
    }

    fn called(&self, needle: &str) -> bool {
        self.calls().iter().any(|line| line.contains(needle))
    }
}

fn view_with(state: &str, draft: bool) -> String {
    json!({"isDraft": draft, "state": state}).to_string()
}

fn pending_graphql() -> String {
    let data: Value = serde_json::from_str(GRAPHQL_OPEN).unwrap();
    json!({"data": data}).to_string()
}

fn mergeable_graphql() -> String {
    let mut data: Value = serde_json::from_str(GRAPHQL_OPEN).unwrap();
    let passing = json!([{"__typename": "CheckRun", "name": "build", "status": "COMPLETED",
        "conclusion": "SUCCESS", "detailsUrl": "u", "startedAt": "2026-09-28T09:00:00Z"}]);
    *data.pointer_mut(CHECKS_PATH).unwrap() = passing;
    *data.pointer_mut(THREADS_PATH).unwrap() = json!([]);
    json!({"data": data}).to_string()
}

fn compare_behind(behind_by: u64) -> String {
    json!({"ahead_by": 1, "behind_by": behind_by, "status": "ahead"}).to_string()
}

fn rebased_view(mergeable: &str) -> String {
    json!({"headRefOid": REBASED_SHA, "mergeable": mergeable}).to_string()
}

fn merge_rules(
    graphql: String,
    repo: &str,
    behind_by: u64,
    merge: Rule,
    delete: Rule,
) -> Vec<Rule> {
    vec![
        answer(NEEDLE_COMPARE, &compare_behind(behind_by)),
        answer(NEEDLE_RULES, RULES_NONE),
        answer(NEEDLE_GRAPHQL, &graphql),
        answer(NEEDLE_UPDATE, ""),
        answer(NEEDLE_VIEW, &rebased_view("MERGEABLE")),
        merge,
        delete,
        answer(NEEDLE_REPO, repo),
    ]
}

fn happy_rules() -> Vec<Rule> {
    merge_rules(
        mergeable_graphql(),
        REPO_ALLOWS_SQUASH,
        0,
        answer(NEEDLE_MERGE, ""),
        answer(NEEDLE_DELETE, ""),
    )
}

#[test]
fn ready_on_a_draft_marks_it_ready() {
    let fake = FakeGh::install(&[answer(NEEDLE_VIEW, VIEW_DRAFT), answer(NEEDLE_READY, "")]);
    let outcome = pr_ready(PR_NUMBER, Some(REPO), false).unwrap();
    assert_eq!(
        outcome,
        ReadyOutcome {
            changed: true,
            draft: false
        }
    );
    assert!(fake.called(NEEDLE_READY));
}

#[test]
fn ready_on_an_already_ready_pr_changes_nothing() {
    let fake = FakeGh::install(&[
        answer(NEEDLE_VIEW, &view_with("OPEN", false)),
        answer(NEEDLE_READY, ""),
    ]);
    let outcome = pr_ready(PR_NUMBER, Some(REPO), false).unwrap();
    assert_eq!(
        outcome,
        ReadyOutcome {
            changed: false,
            draft: false
        }
    );
    assert!(!fake.called(NEEDLE_READY));
}

#[test]
fn ready_on_a_merged_pr_is_refused() {
    let fake = FakeGh::install(&[
        answer(NEEDLE_VIEW, &view_with("MERGED", false)),
        answer(NEEDLE_READY, ""),
    ]);
    let error = pr_ready(PR_NUMBER, Some(REPO), false).unwrap_err();
    assert!(matches!(
        error,
        IntegrationError::Domain(DomainError::Conflict(_))
    ));
    assert!(!fake.called(NEEDLE_READY));
}

#[test]
fn merge_is_refused_with_the_gate_reason_when_the_gate_is_closed() {
    let fake = FakeGh::install(&merge_rules(
        pending_graphql(),
        REPO_ALLOWS_SQUASH,
        0,
        answer(NEEDLE_MERGE, ""),
        answer(NEEDLE_DELETE, ""),
    ));
    let error = pr_merge(PR_NUMBER, Some(REPO), HEAD_SHA, options(BranchFate::Delete)).unwrap_err();
    let IntegrationError::Domain(DomainError::Conflict(reason)) = error else {
        panic!("expected a conflict");
    };
    assert!(!reason.is_empty());
    assert!(!fake.called(NEEDLE_MERGE));
    assert!(!fake.called(NEEDLE_UPDATE));
}

#[test]
fn merge_stops_when_squash_is_disabled_and_tries_no_other_strategy() {
    let fake = FakeGh::install(&merge_rules(
        mergeable_graphql(),
        REPO_DENIES_SQUASH,
        0,
        answer(NEEDLE_MERGE, ""),
        answer(NEEDLE_DELETE, ""),
    ));
    let error = pr_merge(PR_NUMBER, Some(REPO), HEAD_SHA, options(BranchFate::Delete)).unwrap_err();
    assert_eq!(error.to_string(), "squash disabled on this repository");
    assert!(!fake.called(NEEDLE_MERGE));
    assert!(!fake.called("--rebase"));
}

const FAST_POLL: MergeablePoll = MergeablePoll {
    timeout: Duration::from_millis(30),
    interval: Duration::from_millis(5),
};

#[test]
fn merge_on_a_behind_branch_rebases_then_really_merges_on_the_rebased_head() {
    let fake = FakeGh::install(&merge_rules(
        mergeable_graphql(),
        REPO_ALLOWS_SQUASH,
        2,
        answer(NEEDLE_MERGE, ""),
        answer(NEEDLE_DELETE, ""),
    ));
    let outcome = pr_merge(PR_NUMBER, Some(REPO), HEAD_SHA, options(BranchFate::Delete)).unwrap();
    assert!(
        matches!(
            &outcome,
            MergeOutcome::Merged { rebased: true, sha: Some(sha), .. } if sha == REBASED_SHA
        ),
        "{outcome:?}"
    );
    let calls = fake.calls();
    let update = calls
        .iter()
        .position(|line| line.contains(NEEDLE_UPDATE) && line.contains("--rebase"))
        .unwrap();
    let merge = calls
        .iter()
        .position(|line| line.contains(NEEDLE_MERGE))
        .unwrap();
    assert!(update < merge);
    let status_reads = calls
        .iter()
        .filter(|line| line.contains(NEEDLE_GRAPHQL))
        .count();
    assert_eq!(status_reads, 1, "{calls:?}");
    assert!(calls[merge].contains(REBASED_SHA));
    assert!(!calls[merge].contains(HEAD_SHA));
}

#[test]
fn a_rebase_conflict_updates_the_branch_by_merging_the_base() {
    let fake = FakeGh::install(&[
        failure(
            "--rebase",
            "GraphQL: rebase conflict between base and head (updatePullRequestBranch)",
        ),
        answer(NEEDLE_UPDATE, ""),
        answer(NEEDLE_VIEW, &json!({"headRefOid": REBASED_SHA}).to_string()),
    ]);
    let updated = pr_update_branch(PR_NUMBER, Some(REPO)).unwrap();
    assert_eq!(updated.head_sha.as_deref(), Some(REBASED_SHA));
    let updates: Vec<String> = fake
        .calls()
        .into_iter()
        .filter(|line| line.contains(NEEDLE_UPDATE))
        .collect();
    assert_eq!(updates.len(), 2, "{updates:?}");
    assert!(!updates[1].contains("--rebase"), "{updates:?}");
}

#[test]
fn merge_after_a_rebase_fails_when_github_never_computes_mergeable() {
    let unknown = mergeable_graphql().replace("\"MERGEABLE\"", "\"UNKNOWN\"");
    let mut rules = vec![answer(NEEDLE_VIEW, &rebased_view("UNKNOWN"))];
    rules.extend(merge_rules(
        unknown,
        REPO_ALLOWS_SQUASH,
        2,
        answer(NEEDLE_MERGE, ""),
        answer(NEEDLE_DELETE, ""),
    ));
    let fake = FakeGh::install(&rules);
    let error = pr_merge_polling(
        PR_NUMBER,
        Some(REPO),
        HEAD_SHA,
        options(BranchFate::Delete),
        FAST_POLL,
    )
    .unwrap_err();
    assert!(error.to_string().contains("mergeable"), "{error}");
    assert!(fake.called(NEEDLE_UPDATE));
    assert!(!fake.called(NEEDLE_MERGE));
}

fn head(sha: &str) -> Option<String> {
    Some(sha.to_string())
}

#[test]
fn waiting_for_the_rebase_ignores_the_old_head_even_when_it_looks_mergeable() {
    let mut answers = vec![
        (head(HEAD_SHA), Mergeable::Mergeable),
        (head(HEAD_SHA), Mergeable::Unknown),
        (head(REBASED_SHA), Mergeable::Unknown),
        (head(REBASED_SHA), Mergeable::Mergeable),
    ];
    let mut reads = 0;
    let result = wait_for_rebased_head(FAST_POLL, HEAD_SHA, || {
        reads += 1;
        Ok(answers.remove(0))
    });
    assert_eq!(result.unwrap(), REBASED_SHA);
    assert_eq!(reads, 4);
}

#[test]
fn waiting_for_the_rebase_reports_a_conflict_without_polling_further() {
    let mut reads = 0;
    let result = wait_for_rebased_head(FAST_POLL, HEAD_SHA, || {
        reads += 1;
        Ok((head(REBASED_SHA), Mergeable::Conflicting))
    });
    assert!(matches!(result, Err(IntegrationError::BaseConflict(_))));
    assert_eq!(reads, 1);
}

#[test]
fn waiting_for_the_rebase_fails_when_the_head_never_moves() {
    let error = wait_for_rebased_head(FAST_POLL, HEAD_SHA, || {
        Ok((head(HEAD_SHA), Mergeable::Mergeable))
    })
    .unwrap_err();
    assert_eq!(
        error.to_string(),
        "github did not apply the rebase within the allowed time"
    );
}

#[test]
fn merge_reports_a_moved_head() {
    let fake = FakeGh::install(&merge_rules(
        mergeable_graphql(),
        REPO_ALLOWS_SQUASH,
        0,
        failure(
            NEEDLE_MERGE,
            "GraphQL: Head branch was modified. Review and try the merge again. (mergePullRequest)",
        ),
        answer(NEEDLE_DELETE, ""),
    ));
    let error = pr_merge(PR_NUMBER, Some(REPO), HEAD_SHA, options(BranchFate::Delete)).unwrap_err();
    assert_eq!(error.to_string(), "the branch moved since you read it");
    assert!(!fake.called(NEEDLE_DELETE));
}

#[test]
fn merge_squashes_pins_the_head_and_deletes_through_the_api() {
    let fake = FakeGh::install(&happy_rules());
    let outcome = pr_merge(PR_NUMBER, Some(REPO), HEAD_SHA, options(BranchFate::Delete)).unwrap();
    assert_eq!(
        outcome,
        MergeOutcome::Merged {
            rebased: false,
            sha: Some(HEAD_SHA.to_string()),
            branch_deleted: true,
            detail: Vec::new(),
        }
    );
    let calls = fake.calls();
    let merge_call = calls
        .iter()
        .find(|line| line.contains(NEEDLE_MERGE))
        .unwrap();
    assert!(merge_call.contains("--squash"));
    assert!(merge_call.contains("--match-head-commit"));
    assert!(merge_call.contains(HEAD_SHA));
    assert!(!merge_call.contains("--delete-branch"));
    assert!(calls.iter().any(|line| {
        line.contains(NEEDLE_DELETE) && line.contains(&format!("refs/heads/{HEAD_BRANCH}"))
    }));
}

fn options(branch: BranchFate) -> MergeOptions {
    MergeOptions {
        branch,
        checks: CheckPolicy::Require,
    }
}

#[test]
fn merge_outcomes_keep_their_flat_wire_form() {
    let conflict = MergeOutcome::Conflict {
        detail: vec!["x".to_string()],
    };
    assert_eq!(
        serde_json::to_string(&conflict).unwrap(),
        r#"{"merged":false,"conflict":true,"rebased":false,"sha":null,"branchDeleted":false,"detail":["x"]}"#
    );
    let merged = MergeOutcome::Merged {
        rebased: true,
        sha: Some("abc".to_string()),
        branch_deleted: true,
        detail: Vec::new(),
    };
    assert_eq!(
        serde_json::to_string(&merged).unwrap(),
        r#"{"merged":true,"conflict":false,"rebased":true,"sha":"abc","branchDeleted":true,"detail":[]}"#
    );
}

#[test]
fn merge_keeps_the_branch_when_asked() {
    let fake = FakeGh::install(&happy_rules());
    let outcome = pr_merge(PR_NUMBER, Some(REPO), HEAD_SHA, options(BranchFate::Keep)).unwrap();
    assert!(matches!(
        outcome,
        MergeOutcome::Merged {
            branch_deleted: false,
            ..
        }
    ));
    assert!(!fake.called(NEEDLE_DELETE));
}

#[test]
fn merge_survives_a_refused_branch_deletion() {
    let _fake = FakeGh::install(&merge_rules(
        mergeable_graphql(),
        REPO_ALLOWS_SQUASH,
        0,
        answer(NEEDLE_MERGE, ""),
        failure(NEEDLE_DELETE, "Reference cannot be deleted"),
    ));
    let outcome = pr_merge(PR_NUMBER, Some(REPO), HEAD_SHA, options(BranchFate::Delete)).unwrap();
    let MergeOutcome::Merged {
        branch_deleted,
        detail,
        ..
    } = outcome
    else {
        panic!("not merged");
    };
    assert!(!branch_deleted);
    assert_eq!(detail.len(), 1);
    assert!(detail[0].contains("Reference cannot be deleted"));
}

#[test]
fn thread_resolve_records_a_failure_and_still_runs_the_rest() {
    let fake = FakeGh::install(&[
        failure("id=T_B", "thread not found"),
        answer(NEEDLE_GRAPHQL, "{}"),
    ]);
    let ids = ["T_A", "T_B", "T_C"].map(String::from);
    let results = thread_resolve(&ids, ThreadAction::Resolve);
    let summary: Vec<(&str, bool)> = results
        .iter()
        .map(|entry| (entry.id.as_str(), entry.ok))
        .collect();
    assert_eq!(summary, [("T_A", true), ("T_B", false), ("T_C", true)]);
    assert!(results[1]
        .error
        .as_deref()
        .unwrap()
        .contains("thread not found"));
    assert_eq!(results[0].error, None);
    let calls = fake.calls();
    assert_eq!(calls.len(), 3);
    for (call, id) in calls.iter().zip(["id=T_A", "id=T_B", "id=T_C"]) {
        assert!(call.contains(id), "{call}");
        assert!(call.contains("resolveReviewThread"), "{call}");
    }
}

#[test]
fn a_gate_closed_by_a_conflict_alone_is_a_base_conflict() {
    let fake = FakeGh::install(&merge_rules(
        mergeable_graphql().replace(MERGEABLE_VALUE, CONFLICTING_VALUE),
        REPO_ALLOWS_SQUASH,
        0,
        answer(NEEDLE_MERGE, ""),
        answer(NEEDLE_DELETE, ""),
    ));
    let error = pr_merge(PR_NUMBER, Some(REPO), HEAD_SHA, options(BranchFate::Delete)).unwrap_err();
    assert!(
        matches!(error, IntegrationError::BaseConflict(_)),
        "{error:?}"
    );
    assert!(!fake.called(NEEDLE_MERGE));
}

#[test]
fn a_gate_closed_by_a_conflict_and_red_checks_stays_a_plain_conflict() {
    let fake = FakeGh::install(&merge_rules(
        pending_graphql().replace(MERGEABLE_VALUE, CONFLICTING_VALUE),
        REPO_ALLOWS_SQUASH,
        0,
        answer(NEEDLE_MERGE, ""),
        answer(NEEDLE_DELETE, ""),
    ));
    let error = pr_merge(PR_NUMBER, Some(REPO), HEAD_SHA, options(BranchFate::Delete)).unwrap_err();
    assert!(
        matches!(error, IntegrationError::Domain(DomainError::Conflict(_))),
        "{error:?}"
    );
    assert!(!fake.called(NEEDLE_MERGE));
}

#[test]
fn reporting_merge_turns_a_base_conflict_into_an_unmerged_outcome() {
    let fake = FakeGh::install(&merge_rules(
        mergeable_graphql().replace(MERGEABLE_VALUE, CONFLICTING_VALUE),
        REPO_ALLOWS_SQUASH,
        0,
        answer(NEEDLE_MERGE, ""),
        answer(NEEDLE_DELETE, ""),
    ));
    let outcome =
        pr_merge_reporting_conflict(PR_NUMBER, Some(REPO), HEAD_SHA, options(BranchFate::Delete))
            .unwrap();
    assert!(
        matches!(&outcome, MergeOutcome::Conflict { detail } if detail.len() == 1),
        "{outcome:?}"
    );
    assert!(!fake.called(NEEDLE_MERGE));
}

#[test]
fn reporting_merge_turns_a_refusal_by_github_for_conflicts_into_an_unmerged_outcome() {
    let fake = FakeGh::install(&merge_rules(
        mergeable_graphql(),
        REPO_ALLOWS_SQUASH,
        0,
        failure(NEEDLE_MERGE, MERGE_CONFLICT_ERROR),
        answer(NEEDLE_DELETE, ""),
    ));
    let outcome =
        pr_merge_reporting_conflict(PR_NUMBER, Some(REPO), HEAD_SHA, options(BranchFate::Delete))
            .unwrap();
    assert!(!outcome.merged());
    assert!(matches!(outcome, MergeOutcome::Conflict { .. }));
    assert!(fake.called(NEEDLE_MERGE));
    assert!(!fake.called(NEEDLE_DELETE));
}

#[test]
fn reporting_merge_keeps_other_refusals_as_errors() {
    let _fake = FakeGh::install(&merge_rules(
        pending_graphql(),
        REPO_ALLOWS_SQUASH,
        0,
        answer(NEEDLE_MERGE, ""),
        answer(NEEDLE_DELETE, ""),
    ));
    let error =
        pr_merge_reporting_conflict(PR_NUMBER, Some(REPO), HEAD_SHA, options(BranchFate::Delete))
            .unwrap_err();
    assert!(
        matches!(error, IntegrationError::Domain(DomainError::Conflict(_))),
        "{error:?}"
    );
}

#[test]
fn a_behind_branch_whose_update_conflicts_is_a_base_conflict() {
    let mut rules = vec![
        failure(REBASE_FLAG, UPDATE_CONFLICT_ERROR),
        failure(NEEDLE_UPDATE, UPDATE_CONFLICT_ERROR),
    ];
    rules.extend(merge_rules(
        mergeable_graphql(),
        REPO_ALLOWS_SQUASH,
        2,
        answer(NEEDLE_MERGE, ""),
        answer(NEEDLE_DELETE, ""),
    ));
    let fake = FakeGh::install(&rules);
    let error = pr_merge(PR_NUMBER, Some(REPO), HEAD_SHA, options(BranchFate::Delete)).unwrap_err();
    assert!(
        matches!(error, IntegrationError::BaseConflict(_)),
        "{error:?}"
    );
    assert!(!fake.called(NEEDLE_MERGE));
}

fn gate_with(closed: &[GateItemId]) -> Gate {
    let items = [GateItemId::Checks, GateItemId::NoConflict]
        .into_iter()
        .map(|id| crate::pr::GateItem {
            id,
            ok: !closed.contains(&id),
            reason: None,
        })
        .collect::<Vec<_>>();
    Gate {
        ok: closed.is_empty(),
        reason: None,
        items,
    }
}

#[test]
fn closed_by_checks_only_is_true_for_checks_alone() {
    assert!(closed_by_checks_only(&gate_with(&[GateItemId::Checks])));
}

#[test]
fn closed_by_checks_only_is_false_with_another_closed_item() {
    let closed = [GateItemId::Checks, GateItemId::NoConflict];
    assert!(!closed_by_checks_only(&gate_with(&closed)));
}

#[test]
fn closed_by_checks_only_is_false_when_the_gate_is_open() {
    assert!(!closed_by_checks_only(&gate_with(&[])));
}
