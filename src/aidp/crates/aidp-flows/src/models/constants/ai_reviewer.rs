//! The AI reviewer of the approvals policy: its defaults and the legacy spellings kept as aliases.

pub const DEFAULT_REVIEWER_LOGIN: &str = "claude";
pub const DEFAULT_REVIEWER_NAME: &str = "Claude";
/// Classifier answered by the review of the pull request: `pass` or `fail`.
pub const DEFAULT_CODE_REVIEW_CHECK: &str = "claude/code_review";
pub const DEFAULT_DIFF_CHECK: &str = "claude/diff";

/// Legacy YAML key of `ai_review`: accepted forever.
pub const LEGACY_KEY_CLAUDE: &str = "claude";
/// Legacy JSON key of `ai_reviewer_approves`: still emitted, still read.
pub const LEGACY_APPROVES_KEY: &str = "claude_approves";
/// Legacy JSON key of `ai_review` in a rule outcome: still emitted, still read.
pub const LEGACY_RULE_KEY: &str = "claude";

/// Legacy policy file names: read after the neutral ones, which win when both exist.
pub const LEGACY_POLICY_FILE_NAMES: [&str; 2] = [".claude/approvals.yml", ".claude/approvals.yaml"];
/// Legacy protected paths: always protected, whichever policy file is read.
pub const LEGACY_PROTECTED_PATTERNS: [&str; 5] = [
    ".claude/approvals.yml",
    ".claude/approvals.yaml",
    "**/.claude/approvals.yml",
    "**/.claude/approvals.yaml",
    ".claude/classifiers/**",
];
