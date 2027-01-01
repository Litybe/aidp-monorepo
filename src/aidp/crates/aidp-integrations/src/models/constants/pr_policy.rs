//! `gh api` calls and messages behind the approvals policy of a pull request.

pub const RAW_ACCEPT_HEADER: &str = "Accept: application/vnd.github.raw+json";
pub const FACTS_LABEL: &str = "gh api graphql (policy facts)";
pub const FILES_LABEL: &str = "gh api pulls files";
pub const POLICY_LABEL: &str = "gh api contents (policy file)";
/// One line per changed file: its path, its status and the path it was renamed from.
pub const FILES_JQ: &str = ".[] | {path: .filename, status: .status, previous: .previous_filename}";
pub const FACTS_QUERY: &str = "query($owner:String!,$name:String!,$number:Int!){repository(owner:$owner,name:$name){defaultBranchRef{name} pullRequest(number:$number){baseRefName headRefOid additions deletions author{__typename login} commits(first:100){totalCount nodes{commit{authors(first:10){nodes{user{__typename login}}}}}} latestOpinionatedReviews(first:100){nodes{state authorCanPushToRepository author{__typename login} commit{oid}}}}}}";

pub const BOT_TYPENAME: &str = "Bot";
pub const STATUS_ADDED: &str = "added";
pub const STATUS_REMOVED: &str = "removed";
pub const STATUS_COPIED: &str = "copied";

/// Commits read in one page; past it the authors of a pull request are not all known.
pub const MAX_COMMITS: u64 = 100;
/// Changed files past which a pull request is too large to evaluate.
pub const MAX_FILES: usize = 2000;
pub const MISSING_PULL_REQUEST: &str = "the pull request";
pub const NO_REPOSITORY: &str = "cannot resolve the repository";
pub const TOO_MANY_COMMITS: &str = "too many commits to tell who wrote the pull request";
pub const TOO_MANY_FILES: &str = "change too large to evaluate";
