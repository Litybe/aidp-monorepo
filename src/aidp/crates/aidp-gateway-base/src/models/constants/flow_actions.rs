//! Registry names, `aidp` verbs, flags and `with` keys of the flow actions.

pub const ACTION_GIT_CHECKOUT: &str = "git.checkout";
pub const ACTION_GIT_RESTORE: &str = "git.restore";
pub const ACTION_GIT_PUSH: &str = aidp_flows::models::constants::manual::PUBLISH_ACTION;
pub const ACTION_GH_MERGE: &str = aidp_flows::models::constants::merge::MERGE_ACTION;
/// Asks the approvals policy of the repository whether the pull request may merge by itself.
pub const ACTION_APPROVALS_CHECK: &str = aidp_flows::models::constants::merge::POLICY_ACTION;
/// One compile gate of the open Unity editor after `git.checkout`, before the test stage.
pub const ACTION_UNITY_REFRESH: &str = "unity.refresh";
/// Puts the project checkout on the ticket branch and makes the open editor ready for the tests.
pub const ACTION_UNITY_READY: &str = "unity.ready";
/// Local editor sync: clears the Editor noise, puts the project checkout on the ticket branch.
pub const ACTION_UNITY_SYNC: &str = "unity.sync";
/// Local editor sync back to the base branch, at the end of a test flow.
pub const ACTION_UNITY_RESTORE: &str = "unity.restore";
/// State label (and phase) the `ticket.to_test` action sets.
pub const STATE_TO_TEST: &str =
    aidp_tickets::models::enums::state_label::StateLabel::ToTest.suffix();

pub const VERB_FLOW: &str = "flow";
pub const VERB_FLOW_GIT_PUSH: &str = "git-push";
pub const VERB_FLOW_PR_CREATE: &str = "pr-create";
pub const VERB_FLOW_UNITY_REFRESH: &str = "unity-refresh";
pub const VERB_FLOW_UNITY_READY: &str = "unity-ready";
pub const VERB_FLOW_UNITY_SYNC: &str = "unity-sync";
pub const VERB_FLOW_UNITY_RESTORE: &str = "unity-restore";
pub const VERB_FLOW_BUG_CREATE: &str = "bug-create";
pub const VERB_GATEWAY: &str = "gateway";
pub const VERB_GATEWAY_WORKTREES: &str = "worktrees";
pub const VERB_TICKET: &str = "ticket";
pub const VERB_TICKET_LABEL: &str = "label";
pub const VERB_TICKET_COMMENT: &str = "comment";
pub const VERB_TICKET_CLOSE: &str = "close";
pub const VERB_GH: &str = "gh";
pub const VERB_GH_PR_READY: &str = "pr-ready";
pub const VERB_GH_PR_MERGE: &str = "pr-merge";

pub const FLAG_BODY_FILE: &str = "--body-file";
pub const FLAG_EXPECTED_HEAD_SHA: &str = "--expected-head-sha";
/// `aidp gh pr-merge` reports a conflict with the base as an output instead of failing.
pub const FLAG_REPORT_CONFLICT: &str = "--report-conflict";
/// `aidp gh pr-merge` merges although the checks fail or still run.
pub const FLAG_IGNORE_CHECKS: &str = "--ignore-checks";
pub const FLAG_BRANCH: &str = "--branch";
pub const CODE_REVIEW_PASS: &str = aidp_flows::models::constants::policy::CODE_REVIEW_PASS;
pub const CODE_REVIEW_FAIL: &str = aidp_flows::models::constants::policy::CODE_REVIEW_FAIL;
pub const FLAG_DRAFT: &str = "--draft";
pub const FLAG_REPORT_FILE: &str = "--report-file";
pub const FLAG_SUMMARY_PREFIX: &str = "--summary=";

pub const PLACEHOLDER_KEY_ARG: &str = "{key}";
pub const PLACEHOLDER_PR_ARG: &str = "{pr}";
pub const PLACEHOLDER_BRANCH_ARG: &str = "{branch}";
pub const PLACEHOLDER_BODY_FILE_ARG: &str = "{body}";

/// Set by the daemon on a `gh.merge` a human approved or asked by hand, never by a flow.
pub const WITH_IGNORE_CHECKS: &str = "ignore_checks";
pub const WITH_BODY: &str = "body";
pub const WITH_REPORT: &str = "report";
pub const WITH_SUMMARY: &str = "summary";
/// `gh.workflow_run` keys: workflow file, ref, inputs map, artifact name and wait in minutes.
pub const WITH_WORKFLOW: &str = "workflow";
pub const WITH_TIMEOUT_MINUTES: &str = "timeout_minutes";
pub const WITH_REPO: &str = "repo";
pub const WITH_BRANCH: &str = "branch";
/// Minutes `gh.workflow_run` waits when the step names no timeout.
pub const WORKFLOW_RUN_DEFAULT_MINUTES: u64 = 90;
/// Seconds the action outlives the wait of its `aidp gh workflow-run` child.
pub const WORKFLOW_RUN_MARGIN_SECONDS: u64 = 300;
pub const WITH_RUN_DIR: &str = "run_dir";
/// `bug.create` key: one bug past the cap.
pub const WITH_ALLOW_EXTRA: &str = "allow_extra";
/// Run folder of the stage that wrote `with.body`, when it is not the one of `with.run_dir`.
pub const WITH_BODY_DIR: &str = "body_dir";

pub const OUTPUT_SKIPPED: &str = "skipped";
pub const OUTPUT_REASON: &str = "reason";
pub const OUTPUT_WAITING_EXTERNAL: &str = "waiting_external";

/// Failure of a `gh.merge` step run with neither a human approval nor the approvals policy.
pub const MERGE_NOT_APPROVED_MESSAGE: &str =
    "gh.merge refused: no human step of this run was approved and the approvals policy did not allow the merge";
/// `gh.merge` output: the pull request is merged.
pub const OUTPUT_MERGED: &str = aidp_flows::models::constants::merge::OUTPUT_MERGED;
/// `gh.merge` output: the pull request conflicts with its base and was not merged.
pub const OUTPUT_CONFLICT: &str = aidp_flows::models::constants::merge::OUTPUT_CONFLICT;
/// Published by the flow executor after a successful `gh.merge`: `{ key, repo }`.
pub const EVENT_FLOW_MERGED: &str = "flow.merged";
