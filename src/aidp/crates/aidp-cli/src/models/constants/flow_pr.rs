//! File name, PR view fields and messages of `flow pr-create`.

pub const OPEN_PR_STATE: &str = "OPEN";
pub const PR_STATE_FIELD: &str = "state";
pub const PR_NUMBER_FIELD: &str = "number";
pub const PR_URL_FIELD: &str = "url";
pub const PR_REPO_FIELD: &str = "repo";
pub const NO_BRANCH_MESSAGE: &str = "the worktree is on no branch; pass --branch";
pub const NO_OPENED_PR_MESSAGE: &str = "the pull request was created but cannot be read back";
pub const WIKILINK_ALIAS_SEPARATOR: char = '|';
