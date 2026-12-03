//! Keys, fixed values and titles of the approvals policy file.

use super::ai_reviewer::LEGACY_KEY_CLAUDE;

/// Schema version the evaluator reads.
pub const POLICY_VERSION: u64 = 1;
pub const KEY_VERSION: &str = "version";
pub const KEY_RULES: &str = "rules";
pub const KEY_MODE: &str = "mode";
pub const KEY_NESTED: &str = "nested";
pub const KEY_RUN: &str = "run";
pub const KEY_LOCALS: &str = "locals";
pub const KEY_PURPOSE: &str = "purpose";
pub const KEY_PATHS: &str = "paths";
pub const KEY_VERDICT: &str = "verdict";
pub const KEY_IF: &str = "if";
pub const KEY_OVERRIDE: &str = "override";
pub const KEY_ADVISORY: &str = "advisory";
pub const KEY_REUSE: &str = "reuse";
pub const KEY_FINDINGS: &str = "findings";
pub const KEY_USE: &str = "use";
pub const KEY_AI_REVIEW: &str = "ai_review";
pub const KEY_SEATS: &str = "seats";
pub const KEY_MAX_AGE: &str = "max_age";
pub const KEY_COUNT: &str = "count";
pub const KEY_FROM: &str = "from";
pub const KEY_AI_REVIEWER: &str = "ai_reviewer";
pub const KEY_LOGINS: &str = "logins";
pub const KEY_NAME: &str = "name";
pub const KEY_CODE_REVIEW_CHECK: &str = "code_review_check";
pub const KEY_DIFF_CHECK: &str = "diff_check";
pub const KEY_DECISIONS: &str = "decisions";

pub const TOP_LEVEL_KEYS: [&str; 8] = [
    KEY_VERSION,
    KEY_RULES,
    KEY_MODE,
    KEY_NESTED,
    KEY_RUN,
    KEY_LOCALS,
    KEY_AI_REVIEWER,
    KEY_DECISIONS,
];
pub const AI_REVIEWER_KEYS: [&str; 4] =
    [KEY_LOGINS, KEY_NAME, KEY_CODE_REVIEW_CHECK, KEY_DIFF_CHECK];
pub const RULE_KEYS: [&str; 12] = [
    KEY_PURPOSE,
    KEY_PATHS,
    KEY_VERDICT,
    KEY_IF,
    KEY_OVERRIDE,
    KEY_ADVISORY,
    KEY_REUSE,
    KEY_FINDINGS,
    KEY_USE,
    KEY_MODE,
    KEY_NESTED,
    KEY_RUN,
];
/// Keys of a rule of which at least one must be present.
pub const RULE_EFFECT_KEYS: [&str; 4] = [KEY_VERDICT, KEY_ADVISORY, KEY_FINDINGS, KEY_REUSE];
pub const OVERRIDE_KEYS: [&str; 6] = [
    KEY_IF,
    KEY_VERDICT,
    KEY_REUSE,
    KEY_FINDINGS,
    KEY_PURPOSE,
    KEY_USE,
];
/// Keys of an override of which at least one must be present.
pub const OVERRIDE_EFFECT_KEYS: [&str; 3] = [KEY_VERDICT, KEY_REUSE, KEY_FINDINGS];
pub const VERDICT_KEYS: [&str; 4] = [KEY_AI_REVIEW, LEGACY_KEY_CLAUDE, KEY_SEATS, KEY_MAX_AGE];
pub const SEAT_SET_KEYS: [&str; 2] = [KEY_COUNT, KEY_FROM];
pub const NESTED_VALUES: [&str; 2] = ["overwrite", "inherit"];
pub const RUN_VALUES: [&str; 2] = ["sequential", "parallel"];
/// Values of a cell of `decisions`: what to do with a review finding.
pub const DECISION_VALUES: [&str; 3] = ["fix", "ask", "accept"];

pub const MAX_SEATS: u64 = 16;
pub const MAX_SEAT_SETS: usize = 8;
pub const MAX_PARENTHESES_DEPTH: usize = 8;

/// Prefix of a value that names an entry of `locals`.
pub const LOCAL_REFERENCE_PREFIX: char = '@';
/// Prefix of a pattern or a person that takes files or accounts away.
pub const NEGATION_PREFIX: char = '!';
pub const PATH_SEPARATOR: char = '/';
pub const GLOB_ANY_DEPTH: &str = "**";

pub const PEOPLE_HUMANS: &str = "humans";
pub const PEOPLE_BOTS: &str = "bots";
pub const PEOPLE_EVERYONE: &str = "everyone";
pub const PEOPLE_NOBODY: &str = "nobody";
pub const PEOPLE_BOT_PREFIX: &str = "bot:";
pub const BOT_LOGIN_SUFFIX: &str = "[bot]";

pub const FACT_PR_FILES_CHANGED: &str = "pr/files_changed";
pub const FACT_PR_FILES_ADDED: &str = "pr/files_added";
pub const FACT_PR_FILES_REMOVED: &str = "pr/files_removed";
pub const FACT_PR_DIFF_LINES: &str = "pr/diff_lines";
pub const FACT_RULE_FILES_CHANGED: &str = "rule/files_changed";
pub const FACT_RULE_FILES_ADDED: &str = "rule/files_added";
pub const FACT_RULE_FILES_REMOVED: &str = "rule/files_removed";
pub const FACT_PR_AUTHORS: &str = "pr/authors";
pub const FACT_PR_OPENED_BY: &str = "pr/opened_by";
pub const FACT_PR_APPROVED_BY: &str = "pr/approved_by";
pub const FACT_PR_BASE: &str = "pr/base";
/// Right-hand value testing that a list of accounts is empty.
pub const VALUE_EMPTY: &str = "empty";
pub const KEYWORD_TRUE: &str = "true";
pub const KEYWORD_FALSE: &str = "false";
pub const KEYWORD_AND: &str = "AND";
pub const KEYWORD_OR: &str = "OR";
pub const KEYWORD_ANY: &str = "ANY";
pub const KEYWORD_ALL: &str = "ALL";

/// Answers of the review classifier of the pull request: `pass` or `fail`.
pub const CODE_REVIEW_PASS: &str = "pass";
pub const CODE_REVIEW_FAIL: &str = "fail";
/// Answers of the diff classifier, least first.
pub const DIFF_VALUES: [&str; 3] = ["trivial", "same_intent", "different"];

/// File names of the policy, in reading order; the legacy names come after.
pub const POLICY_FILE_NAMES: [&str; 2] = [".aidp/approvals.yml", ".aidp/approvals.yaml"];
/// Files only a person can approve, whatever the rules say.
pub const PROTECTED_PATTERNS: [&str; 10] = [
    ".aidp/approvals.yml",
    ".aidp/approvals.yaml",
    "**/.aidp/approvals.yml",
    "**/.aidp/approvals.yaml",
    ".aidp/classifiers/**",
    "REVIEW.md",
    ".gitmodules",
    ".gitattributes",
    "CODEOWNERS",
    "**/CODEOWNERS",
];

pub const TITLE_APPROVED_PREFIX: &str = "Approved by ";
pub const TITLE_PASSED_NO_APPROVAL_PREFIX: &str = "Passed; no approval from ";
pub const TITLE_BLOCKED: &str = "Blocked by policy";
pub const TITLE_NO_RESULT: &str = "A classifier had no result";
pub const TITLE_WAITING: &str = "Waiting on human review";
pub const TITLE_NO_POLICY: &str = "No policy file on the default branch";
pub const TITLE_POLICY_REFUSED: &str = "Policy file refused";
pub const TITLE_OBSERVE_PREFIX: &str = "(observe mode) ";

pub const NOTE_NO_FILE: &str = "no changed file matches";
pub const NOTE_CONDITION_FALSE: &str = "condition is false";
pub const NOTE_NO_RESULT: &str = "a classifier in the condition had no result";
pub const NOTE_NO_VERDICT: &str = "no verdict: covers no file";
