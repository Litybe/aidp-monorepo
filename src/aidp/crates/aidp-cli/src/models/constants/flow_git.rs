use aidp_core::models::constants::git;

pub const ORIGIN_DEFAULT_REF: &str = "origin/master";
pub const FIX_COMMIT_TYPE: &str = "fix";
pub const FEATURE_COMMIT_TYPE: &str = "feat";
pub const EXCLUDE_MARK: &str = "^";
pub const GIT_HEADS_FLAG: &str = "--heads";
pub const GIT_CREATE_FLAG: &str = "-c";
pub const GIT_AUTHOR_EMAIL_FORMAT: &str = "--format=%ae%x09%cn%x09%ce";
pub const GITHUB_COMMITTER_NAME: &str = "GitHub";
pub const INVALID_BASE_MESSAGE: &str = "invalid base branch name";
pub const GITHUB_COMMITTER_EMAIL: &str = "noreply@github.com";
pub const LOG_FIELD_SEPARATOR: char = '\t';
pub const GIT_CONFIG: &str = "config";
pub const VERIFY_ARGS: [&str; 3] = [git::REV_PARSE, git::VERIFY_FLAG, git::QUIET_FLAG];
