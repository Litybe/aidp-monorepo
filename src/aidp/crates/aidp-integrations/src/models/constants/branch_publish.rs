//! Git arguments, GraphQL documents, limits and messages of the branch publish.

pub const REMOTE_BRANCH_SEPARATOR: &str = "/";
pub const CONFIG: &str = "config";
pub const GET_FLAG: &str = "--get";
pub const ORIGIN_URL_KEY: &str = "remote.origin.url";
pub const LITERAL_PATHS: &str = "core.quotepath=false";
pub const NO_RENAMES_FLAG: &str = "--no-renames";
pub const NUL_FLAG: &str = "-z";
pub const RAW_FLAG: &str = "--raw";
pub const NO_ABBREV_FLAG: &str = "--no-abbrev";
/// Mode of a submodule entry: it has no blob to publish.
pub const GITLINK_MODE: &str = "160000";
pub const BATCH_CHECK_FLAG: &str = "--batch-check";
pub const BATCH_FLAG: &str = "--batch";
pub const LAST_COMMIT_FLAG: &str = "-1";
pub const MESSAGE_FORMAT: &str = "--pretty=%B";
pub const RESET: &str = "reset";
pub const SOFT_FLAG: &str = "--soft";
pub const NUL: u8 = 0;
pub const DELETED_STATUS: char = 'D';
pub const HEADLINE_SEPARATOR: char = '\n';

/// Reads the repository node id and its default branch.
pub const REPOSITORY_QUERY: &str = "query($owner: String!, $name: String!) { repository(owner: $owner, name: $name) { id defaultBranchRef { name } } }";
/// Creates the branch ref on GitHub, at the commit the local branch started from.
pub const CREATE_REF_MUTATION: &str =
    "mutation($input: CreateRefInput!) { createRef(input: $input) { ref { name } } }";
/// Creates one commit GitHub signs, on top of the expected branch head.
pub const CREATE_COMMIT_MUTATION: &str = "mutation($input: CreateCommitOnBranchInput!) { createCommitOnBranch(input: $input) { commit { oid } } }";

pub const REPOSITORY_REQUEST_FILE: &str = "repository.json";
pub const CREATE_REF_REQUEST_FILE: &str = "create-ref.json";
pub const CREATE_COMMIT_REQUEST_FILE: &str = "create-commit.json";

/// Per-file ceiling: the whole commit travels base64 in one GraphQL request.
pub const MAX_FILE_BYTES: u64 = 45 * 1024 * 1024;
/// Ceiling of the base64 payload of one commit, all files together.
pub const MAX_TOTAL_BASE64: usize = 80 * 1024 * 1024;
pub const BYTES_PER_MEBIBYTE: u64 = 1024 * 1024;

pub const DEFAULT_MESSAGE_PREFIX: &str = "chore: update ";
pub const DETACHED_HEAD: &str = "HEAD is detached: the branch to publish is unknown";
pub const WRONG_BRANCH: &str = "the worktree is not on the branch to publish";
pub const DEFAULT_BRANCH_REFUSED: &str = "refusing to publish the repository default branch";
pub const NO_ORIGIN: &str = "remote origin";
pub const UNPARSABLE_ORIGIN: &str = "cannot read owner/name from remote origin";
pub const REMOTE_MOVED: &str =
    "has commits this worktree lacks: bring them into the worktree, then retry";
pub const NOTHING_TO_PUBLISH: &str = "nothing to publish: the branch has no change against";
pub const FILE_TOO_LARGE: &str = "is over the per-file publish limit";
pub const PAYLOAD_TOO_LARGE: &str = "the commit payload is over the publish limit while adding";
pub const NO_DEFAULT_BRANCH: &str = "GitHub reported no default branch";
pub const NO_REPOSITORY_ID: &str = "GitHub reported no repository id";
pub const NO_COMMIT_OID: &str = "GitHub reported no commit oid";
pub const GIT_FAILED: &str = "git failed";
pub const GH_FAILED: &str = "gh api graphql failed";
pub const PATH_NOT_UTF8: &str = "has a name that is not UTF-8";
pub const BAD_SIZE: &str = "git reported no size for";
