//! `gh` arguments, JSON keys and messages of the workflow run action.

pub const COMMAND_WORKFLOW: &str = "workflow";
pub const COMMAND_RUN: &str = "run";
pub const COMMAND_LIST: &str = "list";
pub const COMMAND_DOWNLOAD: &str = "download";
pub const FLAG_EVENT: &str = "--event";
pub const FLAG_LIMIT: &str = "--limit";
pub const FLAG_NAME: &str = "-n";
pub const FLAG_DIR: &str = "-D";
pub const EVENT_DISPATCH: &str = "workflow_dispatch";
pub const LIST_LIMIT: &str = "20";
pub const LIST_FIELDS: &str = "databaseId,createdAt";
pub const VIEW_FIELDS: &str = "status,conclusion,headSha,url";
pub const STATUS_COMPLETED: &str = "completed";
pub const CONCLUSION_SUCCESS: &str = "success";
pub const DEFAULT_REF: &str = "main";
pub const INPUT_SEPARATOR: char = '=';
pub const ARTIFACT_DIR_PREFIX: &str = "workflow-run-";
pub const FALLBACK_DIR: &str = "aidp-workflow-run";
pub const FIND_TIMEOUT_SECONDS: u64 = 300;
pub const FIND_POLL_SECONDS: u64 = 5;
pub const CLOCK_SKEW_SECONDS: i64 = 60;
pub const RUN_NOT_FOUND: &str = "workflow run after dispatch";
pub const RUN_TIMEOUT: &str = "workflow run did not finish within the allowed time";
pub const NO_RUN_SEEN: &str = "none";
pub const BAD_INPUT: &str = "workflow input must be KEY=VALUE, got";
pub const BAD_ARTIFACT_JSON: &str = "artifact file is not valid JSON";
pub const FLAG_COMMIT: &str = "--commit";
pub const API_COMMITS: &str = "commits";
pub const API_RUNS: &str = "actions/runs";
pub const API_ARTIFACTS: &str = "artifacts";
pub const CURRENT_REPO: &str = "{owner}/{repo}";
pub const SHA_QUERY: &str = ".sha";
pub const ARTIFACT_NAMES_QUERY: &str = ".artifacts[] | select(.expired == false) | .name";
pub const COMMIT_LIST_FIELDS: &str =
    "databaseId,workflowName,status,conclusion,headSha,url,createdAt";
pub const SHA_LENGTH: usize = 40;
pub const ACTIVE_STATUSES: [&str; 5] = ["queued", "in_progress", "waiting", "pending", "requested"];
