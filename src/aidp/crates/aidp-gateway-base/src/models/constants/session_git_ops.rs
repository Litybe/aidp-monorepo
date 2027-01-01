//! Git arguments, scopes and messages of the session review pane.

pub const SCOPE_BRANCH: &str = "branch";
pub const SCOPE_LAST: &str = "last";
pub const QUERY_SCOPE: &str = "scope";
pub const HEAD_REF: &str = aidp_core::models::constants::git::HEAD_REF;
pub const PARENT_REF: &str = "HEAD~1";
pub const LAST_RANGE: &str = "HEAD~1..HEAD";
pub const EMPTY_RANGE: &str = "HEAD..HEAD";
pub const MERGE_BASE: &str = aidp_core::models::constants::git::MERGE_BASE;
pub const REV_PARSE: &str = aidp_core::models::constants::git::REV_PARSE;
pub const VERIFY_FLAG: &str = aidp_core::models::constants::git::VERIFY_FLAG;
pub const BASE_BRANCH_CANDIDATES: [&str; 4] = ["origin/main", "main", "origin/master", "master"];
pub const AHEAD_BEHIND_ARGS: [&str; 4] = ["rev-list", "--left-right", "--count", "@{u}...HEAD"];
pub const PATH_SEPARATOR: &str = aidp_core::models::constants::git::PATH_SEPARATOR_ARG;
/// Global git option: `*`, `?`, `[...]` and `:/` in a path are file name characters, not patterns.
pub const LITERAL_PATHSPECS: &str = "--literal-pathspecs";
pub const ADD_ARGS: [&str; 3] = [LITERAL_PATHSPECS, "add", PATH_SEPARATOR];
pub const UNSTAGE_ARGS: [&str; 4] = [LITERAL_PATHSPECS, "restore", "--staged", PATH_SEPARATOR];
pub const REVERT_ARGS: [&str; 3] = [LITERAL_PATHSPECS, "checkout", PATH_SEPARATOR];
pub const COMMIT_ARGS: [&str; 2] = ["commit", "-m"];
pub const ERR_PATH_EMPTY: &str = "path is empty";
pub const ERR_PATH_ABSOLUTE: &str = "path must be relative";
pub const ERR_PATH_TRAVERSAL: &str = "path must not contain '..'";
pub const ERR_PATH_FLAG: &str = "path must not start with '-'";
pub const ERR_PATH_ROOT: &str = "path must name a file, not the repository root";
pub const ERR_PATH_NUL: &str = "path must not contain NUL";
pub const ERR_MESSAGE_EMPTY: &str = "commit message is empty";
pub const ERR_GIT_FAILED: &str = "git command failed";
