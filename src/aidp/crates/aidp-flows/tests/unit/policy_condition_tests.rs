use super::*;
use crate::models::constants::ai_reviewer::DEFAULT_DIFF_CHECK;
use crate::models::enums::{Fact, FileChange, ListFact, NumberFact};
use crate::models::{AiReviewer, ChangedFile, FileCounts};

const AUTHOR: &str = "ana-acme";
const REVIEW: &str = "claude/code_review";
const RISK: &str = "repo/change_risk";

fn file(path: &str, change: FileChange) -> ChangedFile {
    ChangedFile {
        path: path.to_string(),
        change,
    }
}

fn facts() -> PullRequestFacts {
    PullRequestFacts {
        files: vec![
            file("src/a.rs", FileChange::Modified),
            file("src/b.rs", FileChange::Added),
            file("docs/c.md", FileChange::Removed),
        ],
        diff_lines: 40,
        authors: vec![PolicyAccount::new(AUTHOR, false)],
        opened_by: PolicyAccount::new(AUTHOR, false),
        approved_by: Vec::new(),
        base: "release/1.2".to_string(),
        classifiers: [(REVIEW.to_string(), "pass".to_string())]
            .into_iter()
            .collect(),
    }
}

fn answer(text: &str, facts: &PullRequestFacts) -> ConditionAnswer {
    let scope = ConditionScope {
        facts,
        reviewer: &AiReviewer::default(),
        pull_request: FileCounts::of(facts.files.iter()),
        rule: FileCounts {
            changed: 2,
            added: 1,
            removed: 0,
        },
    };
    scope.answer(&parse_condition(text).expect("condition parses"))
}

#[test]
fn answers_a_table_of_conditions() {
    let cases = [
        ("true", ConditionAnswer::True),
        ("false", ConditionAnswer::False),
        ("pr/files_changed > 2", ConditionAnswer::True),
        ("pr/files_changed > 50", ConditionAnswer::False),
        ("pr/files_added = 1", ConditionAnswer::True),
        ("pr/files_removed != 1", ConditionAnswer::False),
        ("pr/diff_lines <= 40", ConditionAnswer::True),
        ("pr/diff_lines<40", ConditionAnswer::False),
        (
            "rule/files_changed = pr/files_changed",
            ConditionAnswer::False,
        ),
        (
            "rule/files_changed < pr/files_changed",
            ConditionAnswer::True,
        ),
        ("pr/base = 'release/**'", ConditionAnswer::True),
        ("pr/base != main", ConditionAnswer::True),
        ("pr/opened_by = ana-acme", ConditionAnswer::True),
        ("pr/opened_by = bot:dependabot", ConditionAnswer::False),
        ("ALL pr/authors = ana-acme", ConditionAnswer::True),
        ("ANY pr/authors = bot:dependabot", ConditionAnswer::False),
        ("pr/approved_by = empty", ConditionAnswer::True),
        ("pr/approved_by != empty", ConditionAnswer::False),
        ("ALL pr/approved_by = humans", ConditionAnswer::False),
        ("claude/code_review = pass", ConditionAnswer::True),
        ("claude/code_review != pass", ConditionAnswer::False),
        ("claude/code_review = fail", ConditionAnswer::False),
        ("repo/change_risk = low", ConditionAnswer::NoResult),
        ("claude/code_review <= medium", ConditionAnswer::NoResult),
        (
            "claude/code_review = pass AND pr/diff_lines <= 20",
            ConditionAnswer::False,
        ),
        (
            "claude/code_review = pass OR repo/change_risk = low",
            ConditionAnswer::True,
        ),
        (
            "repo/change_risk = low AND pr/diff_lines > 1000",
            ConditionAnswer::False,
        ),
        (
            "repo/change_risk = low AND pr/diff_lines > 1",
            ConditionAnswer::NoResult,
        ),
        (
            "repo/change_risk = low OR pr/diff_lines > 1000",
            ConditionAnswer::NoResult,
        ),
        (
            "pr/diff_lines > 1000 OR pr/files_changed = 3 AND pr/files_added = 1",
            ConditionAnswer::True,
        ),
        (
            "(pr/diff_lines > 1000 OR pr/files_changed = 3) AND pr/files_added = 9",
            ConditionAnswer::False,
        ),
    ];
    for (text, expected) in cases {
        assert_eq!(answer(text, &facts()), expected, "{text}");
    }
}

#[test]
fn claude_diff_is_ordered_and_a_number_answer_compares_as_a_number() {
    let mut facts = facts();
    facts
        .classifiers
        .insert(DEFAULT_DIFF_CHECK.to_string(), "trivial".to_string());
    facts.classifiers.insert(RISK.to_string(), "3".to_string());
    assert_eq!(
        answer("claude/diff <= same_intent", &facts),
        ConditionAnswer::True
    );
    assert_eq!(
        answer("claude/diff > same_intent", &facts),
        ConditionAnswer::False
    );
    assert_eq!(
        answer("repo/change_risk < 5", &facts),
        ConditionAnswer::True
    );
}

#[test]
fn refuses_malformed_conditions() {
    let refused = [
        "",
        "pr/files_changed >",
        "pr/files_changed 50",
        "pr/authors = ana-acme",
        "ANY pr/base = main",
        "pr/base < main",
        "ALL pr/approved_by > 2",
        "(pr/files_changed > 1",
        "pr/files_changed > 1 )",
        "pr/base = 'main",
        "pr/files_changed > 1 pr/files_added = 1",
        "(((((((((true)))))))))",
    ];
    for text in refused {
        assert!(
            matches!(parse_condition(text), Err(PolicyError::Condition { .. })),
            "{text}"
        );
    }
}

#[test]
fn the_diff_check_of_the_reviewer_is_ordered() {
    let mut facts = PullRequestFacts::default();
    facts
        .classifiers
        .insert("gamma/diff".to_string(), "trivial".to_string());
    let reviewer = AiReviewer {
        diff_check: "gamma/diff".to_string(),
        ..AiReviewer::default()
    };
    let scope = ConditionScope {
        facts: &facts,
        reviewer: &reviewer,
        pull_request: FileCounts::default(),
        rule: FileCounts::default(),
    };
    let condition = parse_condition("gamma/diff <= same_intent").expect("parses");
    assert_eq!(scope.answer(&condition), ConditionAnswer::True);
}

#[test]
fn a_number_fact_compared_to_a_non_number_is_refused_at_parse() {
    assert!(parse_condition("pr/diff_lines > 5oo").is_err());
    assert!(parse_condition("pr/diff_lines > 500").is_ok());
    assert!(parse_condition("rule/files_changed = pr/files_changed").is_ok());
}

#[test]
fn a_fact_is_resolved_once_at_parse() {
    let cases = [
        ("pr/diff_lines > 1", Fact::Number(NumberFact::PrDiffLines)),
        ("ANY pr/authors = humans", Fact::List(ListFact::Authors)),
        ("pr/approved_by = empty", Fact::List(ListFact::ApprovedBy)),
        ("pr/base = main", Fact::Base),
        ("pr/opened_by = bots", Fact::OpenedBy),
        ("pr/unknown = x", Fact::Classifier("pr/unknown".to_string())),
    ];
    for (text, expected) in cases {
        assert!(
            matches!(
                parse_condition(text),
                Ok(PolicyCondition::Compare { left, .. }) if left == expected
            ),
            "{text}"
        );
    }
}
