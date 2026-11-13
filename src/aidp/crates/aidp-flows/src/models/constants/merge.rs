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
