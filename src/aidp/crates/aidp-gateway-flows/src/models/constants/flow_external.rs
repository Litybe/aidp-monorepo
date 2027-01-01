//! Wire names, limits and messages of the external executor.

/// Results kept to answer a replayed post.
pub const MAX_RESULT_DIGESTS: usize = 64;

pub const DEFAULT_ERROR_REASON: &str = "external action failed";

pub const FLOW_NOT_ACTIVE: &str = "the run is paused, aborted or finished";
pub const KIND_MISMATCH: &str = "the outcome does not fit the kind of the job";
pub const UNKNOWN_JOB: &str = "no external job";
/// Prefix of the id of an agent job, which routes a result to the agent board.
pub const AGENT_ID_PREFIX: &str = "agent:";

/// `with` key a `jira.transition` job carries when the vault maps its target.
pub const WITH_STATUS: &str = "status";
pub const WITH_TO: &str = "to";
