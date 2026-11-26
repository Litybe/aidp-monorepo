/// Name of the flow action that merges a pull request.
pub const MERGE_ACTION: &str = "gh.merge";
/// Prefix of the deployment actions (`deploy.dev`): a human gate before one is never skipped.
pub const DEPLOY_ACTION_PREFIX: &str = "deploy.";
/// `gh.merge` output: the pull request is merged.
pub const OUTPUT_MERGED: &str = "merged";
/// `gh.merge` output: the pull request conflicts with its base and was not merged.
pub const OUTPUT_CONFLICT: &str = "conflict";
/// Output of a human step holding its decision.
pub const OUTPUT_DECISION: &str = "decision";
/// Detail of a run that would end `done` while its last merge reported a conflict.
pub const MERGE_NOT_DONE_DETAIL: &str = "gh.merge reported a conflict and nothing was merged";
/// Ticket field holding the GitHub metadata of a mirror.
pub const TICKET_GITHUB: &str = "github";
/// Field of the GitHub metadata naming the branch the ticket's pull request targets.
pub const GITHUB_BASE_BRANCH: &str = "base_branch";
/// Branch names a merge into which always needs a human approval.
pub const DEFAULT_BRANCH_NAMES: [&str; 2] = ["main", "master"];
/// Name of the flow action that asks the approvals policy about the pull request.
pub const POLICY_ACTION: &str = "approvals.check";
/// `approvals.check` output: the policy allows the merge without a person.
pub const OUTPUT_AUTO_MERGE: &str = "auto_merge";
/// `approvals.check` output: the head commit the policy read.
pub const OUTPUT_HEAD_SHA: &str = "head_sha";
