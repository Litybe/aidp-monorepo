//! The words of the in-memory `git`.

pub const REMOTES_PREFIX: &str = "refs/remotes/";
pub const FORMAT_PREFIX: &str = "--format=";
pub const COMMIT_TIMESTAMP: &str = "2026-01-01T00:00:00+00:00";
pub const ABBREVIATION_LENGTH: usize = 7;
pub const ID_LENGTH: usize = 40;

pub const EXIT_OK: i32 = 0;
pub const EXIT_FAILED: i32 = 1;
pub const EXIT_FATAL: i32 = 128;

pub const CMD_CONFIG: &str = "config";
pub const CMD_SHOW: &str = "show";

pub const SEVERAL_MERGE_HEADS: &str = "fatal: Cannot fast-forward to multiple branches.";

pub const FLAG_BRANCH_CREATE: &str = "-b";
pub const FLAG_DELETE: &str = "-d";
pub const FLAG_FORCE_SHORT: &str = "-f";
pub const FLAG_NUL: &str = "-z";
pub const FLAG_REVERSE: &str = "--reverse";
pub const FLAG_UNTRACKED_ALL: &str = "--untracked-files=all";

pub const STATUS_CLEAN: char = ' ';
pub const STATUS_ADDED: char = 'A';
pub const STATUS_DELETED: char = 'D';
pub const STATUS_MODIFIED: char = 'M';
pub const STATUS_UNTRACKED: &str = "??";

pub const NO_PATCH_FILE: &str = "/dev/null";
pub const PATCH_OLD_PREFIX: &str = "--- ";
pub const PATCH_NEW_PREFIX: &str = "+++ ";
pub const PATCH_HUNK_PREFIX: &str = "@@ ";
pub const DIFF_PATH_LEFT: &str = "a/";
pub const DIFF_PATH_RIGHT: &str = "b/";

pub const UNSUPPORTED: &str = "fake git: unsupported";
pub const NOT_A_REPOSITORY: &str = "fatal: not a git repository";
pub const UNKNOWN_REVISION: &str = "fatal: ambiguous argument: unknown revision";
pub const MISSING_PATH: &str = "error: pathspec did not match any file known to git";
pub const BRANCH_EXISTS: &str = "fatal: a branch with that name already exists";
pub const NO_SUCH_REMOTE: &str = "fatal: no such remote";
pub const PATCH_REMOVED: &str = "-";
pub const PATCH_ADDED: &str = "+";
pub const PROGRAM_REFUSED: &str = "fake git: unsupported program, only git is answered";
pub const EXCLUDE_PREFIX: char = '^';
pub const AUTHOR_EMAIL: &str = "t@example.com";
pub const BRANCH_HELD: &str = "fatal: branch is already used by another worktree";
