//! `gh api` calls and payload keys behind the approvals policy of a pull request.

pub const API_COMMAND: &str = "api";
pub const GRAPHQL_COMMAND: &str = "graphql";
pub const STRING_FIELD: &str = "-f";
pub const TYPED_FIELD: &str = "-F";
pub const HEADER_FLAG: &str = "-H";
pub const PAGINATE_FLAG: &str = "--paginate";
pub const JQ_FLAG: &str = "--jq";
pub const QUERY_FIELD: &str = "query=";
pub const OWNER_FIELD: &str = "owner=";
pub const NAME_FIELD: &str = "name=";
pub const NUMBER_FIELD: &str = "number=";
pub const RAW_ACCEPT_HEADER: &str = "Accept: application/vnd.github.raw+json";
pub const FACTS_LABEL: &str = "gh api graphql (policy facts)";
pub const FILES_LABEL: &str = "gh api pulls files";
pub const POLICY_LABEL: &str = "gh api contents (policy file)";
/// One line per changed file: its path, its status and the path it was renamed from.
pub const FILES_JQ: &str = ".[] | {path: .filename, status: .status, previous: .previous_filename}";
pub const FACTS_QUERY: &str = "query($owner:String!,$name:String!,$number:Int!){repository(owner:$owner,name:$name){defaultBranchRef{name} pullRequest(number:$number){baseRefName headRefOid additions deletions author{__typename login} commits(first:100){totalCount nodes{commit{authors(first:10){nodes{user{__typename login}}}}}} latestOpinionatedReviews(first:100){nodes{state authorCanPushToRepository author{__typename login} commit{oid}}}}}}";

pub const REPOSITORY_POINTER: &str = "/data/repository";
pub const DEFAULT_BRANCH_POINTER: &str = "/defaultBranchRef/name";
pub const PULL_REQUEST_KEY: &str = "pullRequest";
pub const BASE_KEY: &str = "baseRefName";
pub const HEAD_SHA_KEY: &str = "headRefOid";
pub const ADDITIONS_KEY: &str = "additions";
pub const DELETIONS_KEY: &str = "deletions";
pub const AUTHOR_KEY: &str = "author";
pub const LOGIN_KEY: &str = "login";
pub const TYPENAME_KEY: &str = "__typename";
pub const BOT_TYPENAME: &str = "Bot";
pub const COMMITS_TOTAL_POINTER: &str = "/commits/totalCount";
pub const COMMITS_NODES_POINTER: &str = "/commits/nodes";
pub const COMMIT_AUTHORS_POINTER: &str = "/commit/authors/nodes";
pub const USER_KEY: &str = "user";
pub const REVIEWS_NODES_POINTER: &str = "/latestOpinionatedReviews/nodes";
pub const REVIEW_STATE_KEY: &str = "state";
pub const REVIEW_APPROVED: &str = "APPROVED";
pub const REVIEW_CAN_PUSH_KEY: &str = "authorCanPushToRepository";
pub const REVIEW_COMMIT_POINTER: &str = "/commit/oid";
pub const FILE_PATH_KEY: &str = "path";
pub const FILE_STATUS_KEY: &str = "status";
pub const FILE_PREVIOUS_KEY: &str = "previous";
pub const STATUS_ADDED: &str = "added";
pub const STATUS_REMOVED: &str = "removed";
pub const STATUS_COPIED: &str = "copied";

/// Commits read in one page; past it the authors of a pull request are not all known.
pub const MAX_COMMITS: u64 = 100;
/// Changed files past which a pull request is too large to evaluate.
pub const MAX_FILES: usize = 2000;
/// Key of `~/.aidp/config.json` that describes the AI reviewer.
pub const AI_REVIEWER_CONFIG_KEY: &str = "ai_reviewer";
/// What `gh api` prints when the endpoint answers 404.
pub const NOT_FOUND_MARKER: &str = "HTTP 404";
pub const MISSING_PULL_REQUEST: &str = "the pull request";
pub const NO_REPOSITORY: &str = "cannot resolve the repository";
pub const TOO_MANY_COMMITS: &str = "too many commits to tell who wrote the pull request";
pub const TOO_MANY_FILES: &str = "change too large to evaluate";
