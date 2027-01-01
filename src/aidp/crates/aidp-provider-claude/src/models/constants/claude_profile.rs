//! Constants of the Claude rules of an autonomous session: launch flags and deny rules.

pub const DISALLOWED_TOOLS_FLAG: &str = "--disallowedTools";
pub const ASK_USER_QUESTION_TOOL: &str = "AskUserQuestion";
pub const ALLOWED_TOOLS_FLAG: &str = "--allowedTools";
pub const ADD_DIR_FLAG: &str = "--add-dir";
pub const PUSH_BRANCH_DENY_RULES: &[&str] = &[
    "Bash(git push origin +*)",
    "Bash(git push --mirror*)",
    "Bash(git push --all*)",
    "Bash(git push --tags*)",
    "Bash(git push --prune*)",
];
pub const ALLOW_PUSH_TRACKING: &str = "Bash(git push)";
pub const ALLOW_PUSH_ORIGIN_PREFIX: &str = "Bash(git push origin ";
pub const ALLOW_PUSH_HEAD_PREFIX: &str = "Bash(git push origin HEAD:";
pub const RULE_SUFFIX: &str = ")";
pub const BRANCH_DOUBLE_DOT: &str = "..";
pub const BRANCH_FORBIDDEN_LEADING: char = '-';
pub const BRANCH_FORBIDDEN_CHARS: &[char] = &['*', '(', ')', '~', '^', ':', '?', '[', '\\'];
pub const DENY_RULES: &[&str] = &[
    "Bash(git push --force*)",
    "Bash(git push -f*)",
    "Bash(git push --force-with-lease*)",
    "Bash(git push origin master*)",
    "Bash(git push origin main*)",
    "Bash(git push --delete*)",
    "Bash(git push origin :*)",
    "Bash(gh pr merge*)",
    "Bash(gh pr close*)",
    "Bash(rm -rf*)",
    "Edit(~/.aidp/**)",
    "Write(~/.aidp/**)",
    "Read(**/.env*)",
    "Read(~/.ssh/**)",
    "Read(~/.aws/**)",
    "Read(**/Library/**)",
    "Read(**/Temp/**)",
    "Read(**/obj/**)",
];
