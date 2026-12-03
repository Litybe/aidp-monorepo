use super::*;
use crate::models::constants::ai_reviewer::{
    DEFAULT_CODE_REVIEW_CHECK, DEFAULT_DIFF_CHECK, LEGACY_POLICY_FILE_NAMES,
    LEGACY_PROTECTED_PATTERNS,
};
use crate::models::constants::policy::{
    CODE_REVIEW_FAIL, CODE_REVIEW_PASS, PEOPLE_HUMANS, POLICY_FILE_NAMES, PROTECTED_PATTERNS,
};
use crate::models::enums::FileChange;
use crate::models::PolicyAccount;
use crate::policy::{admits, parse_policy};

const STARTER: &str = include_str!("../fixtures/policy/starter.yaml");
const SOLO: &str = include_str!("../fixtures/policy/solo.yaml");
const SOLO_AUTO_MERGE: &str = include_str!("../fixtures/policy/solo_auto_merge.yaml");
const LOCALS: &str = include_str!("../fixtures/policy/locals.yaml");
const OUTSIDER: &str = include_str!("../fixtures/policy/outsider.yaml");
const CONDITIONS: &str = include_str!("../fixtures/policy/conditions.yaml");
const RULE_CLASSIFIER: &str = include_str!("../fixtures/policy/rule_condition_classifier.yaml");
const RULE_OBSERVE: &str = include_str!("../fixtures/policy/rule_observe.yaml");
const AUTHOR: &str = "ana-acme";
const REVIEWER: &str = "ben-acme";
const CODE_FILE: &str = "Assets/Scripts/Player.cs";
const APPROVED: &str = "Approved by Claude";
const PASSED: &str = "Passed; no approval from Claude";
const WAITING: &str = "(observe mode) Waiting on human review (1/2)";
const BLOCKED: &str = "Blocked by policy";
const NO_RESULT: &str = "A classifier had no result";
const OBSERVED_APPROVED: &str = "(observe mode) Approved by Claude";
const LEGACY_APPROVES_KEY: &str = "claude_approves";
const LEGACY_RULE_KEY: &str = "claude";
const REVIEW_CHECK: &str = "claude/code_review";
const DIFF_CHECK: &str = "claude/diff";
const POLICY_FILES: [&str; 2] = [".claude/approvals.yml", ".claude/approvals.yaml"];
const NEUTRAL_POLICY_FILES: [&str; 2] = [".aidp/approvals.yml", ".aidp/approvals.yaml"];
const NEUTRAL_PROTECTED: [&str; 5] = [
    ".aidp/approvals.yml",
    ".aidp/approvals.yaml",
    "**/.aidp/approvals.yml",
    "**/.aidp/approvals.yaml",
    ".aidp/classifiers/**",
];
const PROTECTED: [&str; 10] = [
    ".claude/approvals.yml",
    ".claude/approvals.yaml",
    "**/.claude/approvals.yml",
    "**/.claude/approvals.yaml",
    ".claude/classifiers/**",
    "REVIEW.md",
    ".gitmodules",
    ".gitattributes",
    "CODEOWNERS",
    "**/CODEOWNERS",
];

fn facts(paths: &[&str], review: Option<&str>) -> PullRequestFacts {
    PullRequestFacts {
        files: paths
            .iter()
            .map(|path| ChangedFile {
                path: path.to_string(),
                change: FileChange::Modified,
            })
            .collect(),
        diff_lines: 10,
        authors: vec![PolicyAccount::new(AUTHOR, false)],
        opened_by: PolicyAccount::new(AUTHOR, false),
        approved_by: Vec::new(),
        base: "main".to_string(),
        classifiers: review
            .map(|answer| (DEFAULT_CODE_REVIEW_CHECK.to_string(), answer.to_string()))
            .into_iter()
            .collect(),
    }
}

fn decide(policy: &str, facts: &PullRequestFacts) -> PolicyDecision {
    evaluate(
        &parse_policy(policy).expect("policy parses"),
        facts,
        &AiReviewer::default(),
    )
}

#[test]
fn solo_policy_merges_on_a_passing_review() {
    let decision = decide(SOLO, &facts(&[CODE_FILE], Some(CODE_REVIEW_PASS)));
    assert_eq!(decision.check, PolicyCheck::Pass);
    assert!(decision.ai_reviewer_approves);
    assert!(decision.auto_merge);
    assert_eq!(decision.mode, PolicyMode::Enforce);
    assert_eq!(decision.title, APPROVED);
    assert_eq!(decision.seats[0].filled, 1);
}

#[test]
fn solo_policy_never_merges_on_a_failing_or_missing_review() {
    for review in [Some(CODE_REVIEW_FAIL), None] {
        let decision = decide(SOLO, &facts(&[CODE_FILE], review));
        assert_eq!(decision.check, PolicyCheck::Pass, "{review:?}");
        assert!(!decision.ai_reviewer_approves, "{review:?}");
        assert!(!decision.auto_merge, "{review:?}");
        assert_eq!(decision.title, PASSED);
    }
}

#[test]
fn the_solo_auto_merge_policy_merges_only_a_clean_passing_review() {
    let pass = Some(CODE_REVIEW_PASS);
    assert!(decide(SOLO_AUTO_MERGE, &facts(&[CODE_FILE], pass)).auto_merge);
    let mut removed = facts(&[CODE_FILE], pass);
    removed.files[0].change = FileChange::Removed;
    assert!(!decide(SOLO_AUTO_MERGE, &removed).auto_merge);
    let ci = facts(&[CODE_FILE, ".github/workflows/pr-checks.yml"], pass);
    assert!(!decide(SOLO_AUTO_MERGE, &ci).auto_merge);
    assert!(!decide(SOLO_AUTO_MERGE, &facts(&[CODE_FILE], None)).auto_merge);
}

#[test]
fn the_strictest_rule_wins_on_a_sensitive_path() {
    let paths = [CODE_FILE, ".github/workflows/pr-checks.yml"];
    let decision = decide(SOLO, &facts(&paths, Some(CODE_REVIEW_PASS)));
    assert!(!decision.auto_merge);
    assert_eq!(decision.rules[1].ai_review, Some(AiReviewVerdict::Comments));
    let excluded = decide(
        SOLO,
        &facts(&[".claude/BIBLE/01_canon/a.md"], Some(CODE_REVIEW_PASS)),
    );
    assert!(excluded.auto_merge);
    assert!(!excluded.rules[1].applied);
}

#[test]
fn a_protected_file_is_never_approved_by_claude() {
    let policy = "version: 1\nrules:\n  - { purpose: \"p\", paths: [\"**\"], verdict: { claude: approves, seats: 0 } }\n";
    for path in [
        ".claude/approvals.yaml",
        "svc/.claude/approvals.yml",
        ".aidp/approvals.yml",
        "REVIEW.md",
        "docs/CODEOWNERS",
    ] {
        let decision = decide(policy, &facts(&[path], None));
        assert_eq!(decision.check, PolicyCheck::Pass);
        assert!(!decision.ai_reviewer_approves, "{path}");
        assert_eq!(decision.protected, vec![path.to_string()]);
    }
    assert!(decide(policy, &facts(&[CODE_FILE], None)).auto_merge);
}

#[test]
fn the_neutral_policy_and_classifier_paths_are_protected_like_the_legacy_ones() {
    let policy = "version: 1\nrules:\n  - { purpose: \"p\", paths: [\"**\"], verdict: { ai_review: approves, seats: 0 } }\n";
    let pairs = [
        (".claude/approvals.yml", ".aidp/approvals.yml"),
        (".claude/approvals.yaml", ".aidp/approvals.yaml"),
        ("svc/.claude/approvals.yml", "svc/.aidp/approvals.yml"),
        ("a/b/.claude/approvals.yaml", "a/b/.aidp/approvals.yaml"),
        (".claude/classifiers/x", ".aidp/classifiers/x"),
    ];
    for (legacy, neutral) in pairs {
        for path in [legacy, neutral] {
            let decision = decide(policy, &facts(&[CODE_FILE, path], None));
            assert!(!decision.ai_reviewer_approves, "{path}");
            assert!(!decision.auto_merge, "{path}");
            assert_eq!(decision.protected, vec![path.to_string()], "{path}");
        }
    }
}

#[test]
fn observe_mode_reports_and_never_merges() {
    let mut facts = facts(&[CODE_FILE], Some(CODE_REVIEW_PASS));
    facts.approved_by = vec![PolicyAccount::new(REVIEWER, false)];
    let decision = decide(STARTER, &facts);
    assert_eq!(decision.mode, PolicyMode::Observe);
    assert!(decision.ai_reviewer_approves);
    assert!(!decision.auto_merge);
    assert_eq!(decision.title, format!("{TITLE_OBSERVE_PREFIX}{APPROVED}"));
}

#[test]
fn a_rule_in_observe_mode_holds_the_merge_only_when_it_applies() {
    assert!(decide(RULE_OBSERVE, &facts(&["src/a.rs"], None)).auto_merge);
    let mixed = decide(RULE_OBSERVE, &facts(&["src/a.rs", "docs/a.md"], None));
    assert!(mixed.ai_reviewer_approves);
    assert!(!mixed.auto_merge);
    assert_eq!(mixed.mode, PolicyMode::Observe);
}

#[test]
fn empty_seats_wait_for_a_person() {
    let decision = decide(STARTER, &facts(&[CODE_FILE], Some(CODE_REVIEW_FAIL)));
    assert_eq!(decision.check, PolicyCheck::Waiting);
    assert_eq!(decision.seats[0].count, 2);
    assert_eq!(decision.seats[0].filled, 1);
    assert_eq!(
        decision.title,
        format!("{TITLE_OBSERVE_PREFIX}{TITLE_WAITING} (1/2)")
    );
}

#[test]
fn an_author_fills_one_seat_and_approvers_the_rest() {
    let mut two_authors = facts(&[CODE_FILE], None);
    two_authors
        .authors
        .push(PolicyAccount::new("cy-acme", false));
    assert_eq!(decide(STARTER, &two_authors).seats[0].filled, 1);
    let mut approved = facts(&[CODE_FILE], None);
    approved.approved_by = vec![
        PolicyAccount::new(REVIEWER, false),
        PolicyAccount::new("dependabot", true),
    ];
    let decision = decide(STARTER, &approved);
    assert_eq!(decision.seats[0].filled, 2);
    assert_eq!(decision.check, PolicyCheck::Pass);
}

#[test]
fn a_set_that_excludes_authors_needs_someone_else() {
    let alone = decide(OUTSIDER, &facts(&[CODE_FILE], None));
    assert_eq!(alone.check, PolicyCheck::Waiting);
    let mut reviewed = facts(&[CODE_FILE], None);
    reviewed.approved_by = vec![PolicyAccount::new(REVIEWER, false)];
    let decision = decide(OUTSIDER, &reviewed);
    assert_eq!(decision.check, PolicyCheck::Pass);
    assert!(!decision.ai_reviewer_approves);
}

#[test]
fn a_team_seat_cannot_be_filled() {
    let mut facts = facts(&["services/payments/api/charge.rs"], None);
    facts.approved_by = vec![PolicyAccount::new(REVIEWER, false)];
    let decision = decide(LOCALS, &facts);
    assert_eq!(decision.check, PolicyCheck::Waiting);
    assert_eq!(
        decision
            .seats
            .iter()
            .map(|seat| seat.filled)
            .collect::<Vec<_>>(),
        vec![2, 0, 2]
    );
}

#[test]
fn rule_conditions_pick_the_rules_that_apply() {
    let large = decide(CONDITIONS, &facts(&["a", "b", "c"], None));
    assert_eq!(large.check, PolicyCheck::Fail);
    assert_eq!(large.title, TITLE_BLOCKED);
    assert!(!large.auto_merge);
    let small = decide(CONDITIONS, &facts(&["a"], None));
    assert_eq!(small.check, PolicyCheck::Pass);
    assert!(!small.ai_reviewer_approves);
    assert_eq!(small.rules[0].note.as_deref(), Some(NOTE_CONDITION_FALSE));
    assert_eq!(small.rules[1].note.as_deref(), Some(NOTE_CONDITION_FALSE));
}

#[test]
fn a_rule_condition_with_no_classifier_result_fails_the_check() {
    let decision = decide(RULE_CLASSIFIER, &facts(&[CODE_FILE], None));
    assert_eq!(decision.check, PolicyCheck::Fail);
    assert_eq!(decision.title, TITLE_NO_RESULT);
    assert!(!decision.auto_merge);
    assert!(
        decide(
            RULE_CLASSIFIER,
            &facts(&[CODE_FILE], Some(CODE_REVIEW_PASS))
        )
        .auto_merge
    );
    let failed = decide(
        RULE_CLASSIFIER,
        &facts(&[CODE_FILE], Some(CODE_REVIEW_FAIL)),
    );
    assert_eq!(failed.uncovered, vec![CODE_FILE.to_string()]);
    assert!(!failed.ai_reviewer_approves);
}

#[test]
fn an_uncovered_file_or_an_empty_pull_request_is_not_approved() {
    let partial = decide(RULE_OBSERVE, &facts(&["src/a.rs", "README.md"], None));
    assert_eq!(partial.uncovered, vec!["README.md".to_string()]);
    assert!(!partial.ai_reviewer_approves);
    let empty = decide(SOLO, &facts(&[], Some(CODE_REVIEW_PASS)));
    assert!(!empty.ai_reviewer_approves);
    assert_eq!(empty.rules[0].note.as_deref(), Some(NOTE_NO_FILE));
}

#[test]
fn the_decision_serializes_in_snake_case() {
    let decision = decide(SOLO, &facts(&[CODE_FILE], Some(CODE_REVIEW_PASS)));
    let json = serde_json::to_value(&decision).expect("serializes");
    assert_eq!(json["check"], "pass");
    assert_eq!(json["mode"], "enforce");
    assert_eq!(json["auto_merge"], true);
    assert_eq!(json["rules"][0]["claude"], "approves");
}

#[test]
fn titles_and_the_legacy_keys_are_pinned() {
    let approved = decide(SOLO, &facts(&[CODE_FILE], Some(CODE_REVIEW_PASS)));
    assert_eq!(approved.title, APPROVED);
    assert_eq!(decide(SOLO, &facts(&[CODE_FILE], None)).title, PASSED);
    let observed = decide(STARTER, &facts(&[CODE_FILE], Some(CODE_REVIEW_PASS)));
    assert_eq!(observed.title, OBSERVED_APPROVED);
    let waiting = decide(STARTER, &facts(&[CODE_FILE], Some(CODE_REVIEW_FAIL)));
    assert_eq!(waiting.title, WAITING);
    assert_eq!(
        decide(CONDITIONS, &facts(&["a", "b", "c"], None)).title,
        BLOCKED
    );
    assert_eq!(
        decide(RULE_CLASSIFIER, &facts(&[CODE_FILE], None)).title,
        NO_RESULT
    );
    let json = serde_json::to_value(&approved).expect("serializes");
    assert_eq!(json[LEGACY_APPROVES_KEY], true);
    assert_eq!(json["ai_reviewer_approves"], true);
    assert_eq!(json["rules"][0]["ai_review"], "approves");
    assert_eq!(json["rules"][0][LEGACY_RULE_KEY], "approves");
}

#[test]
fn the_default_names_and_paths_are_pinned() {
    assert_eq!(DEFAULT_CODE_REVIEW_CHECK, REVIEW_CHECK);
    assert_eq!(DEFAULT_DIFF_CHECK, DIFF_CHECK);
    assert_eq!(LEGACY_POLICY_FILE_NAMES, POLICY_FILES);
    assert_eq!(POLICY_FILE_NAMES, NEUTRAL_POLICY_FILES);
    assert_eq!(PROTECTED_PATTERNS[..5], NEUTRAL_PROTECTED);
    assert_eq!(PROTECTED_PATTERNS[5..], PROTECTED[5..]);
    assert_eq!(LEGACY_PROTECTED_PATTERNS, PROTECTED[..5]);
}

fn other_reviewer() -> AiReviewer {
    AiReviewer {
        logins: vec!["gpt-review".to_string()],
        name: "Gamma".to_string(),
        code_review_check: "gamma/review".to_string(),
        diff_check: "gamma/diff".to_string(),
    }
}

#[test]
fn another_reviewer_name_is_substituted_in_the_titles() {
    let mut passing = facts(&[CODE_FILE], None);
    passing
        .classifiers
        .insert("gamma/review".to_string(), CODE_REVIEW_PASS.to_string());
    let policy = parse_policy(&SOLO.replace(DEFAULT_CODE_REVIEW_CHECK, "gamma/review"))
        .expect("policy parses");
    let reviewer = other_reviewer();
    assert_eq!(
        evaluate(&policy, &passing, &reviewer).title,
        "Approved by Gamma"
    );
    let missing = evaluate(&policy, &facts(&[CODE_FILE], None), &reviewer);
    assert_eq!(missing.title, "Passed; no approval from Gamma");
}

#[test]
fn another_reviewer_login_is_never_a_human_seat() {
    let humans = vec![PEOPLE_HUMANS.to_string()];
    let account = PolicyAccount::new("GPT-Review", false);
    assert!(!admits(
        &humans,
        &account,
        &facts(&[], None),
        &other_reviewer()
    ));
    assert!(admits(
        &humans,
        &account,
        &facts(&[], None),
        &AiReviewer::default()
    ));
}
