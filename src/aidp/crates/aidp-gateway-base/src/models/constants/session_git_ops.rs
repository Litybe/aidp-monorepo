//! Git arguments, scopes and messages of the session review pane.

pub const PARENT_REF: &str = "HEAD~1";
pub const LAST_RANGE: &str = "HEAD~1..HEAD";
pub const EMPTY_RANGE: &str = "HEAD..HEAD";
pub const BASE_BRANCH_CANDIDATES: [&str; 4] = ["origin/main", "main", "origin/master", "master"];
pub const AHEAD_BEHIND_ARGS: [&str; 4] = ["rev-list", "--left-right", "--count", "@{u}...HEAD"];
use aidp_core::models::constants::git::PATH_SEPARATOR_ARG as PATH_SEPARATOR;
/// Global git option: `*`, `?`, `[...]` and `:/` in a path are file name characters, not patterns.
pub const LITERAL_PATHSPECS: &str = "--literal-pathspecs";
pub const ADD_ARGS: [&str; 3] = [LITERAL_PATHSPECS, "add", PATH_SEPARATOR];
pub const UNSTAGE_ARGS: [&str; 4] = [LITERAL_PATHSPECS, "restore", "--staged", PATH_SEPARATOR];
pub const REVERT_ARGS: [&str; 3] = [LITERAL_PATHSPECS, "checkout", PATH_SEPARATOR];
pub const COMMIT_ARGS: [&str; 2] = ["commit", "-m"];
pub const ERR_GIT_FAILED: &str = "git command failed";
