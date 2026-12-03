use super::*;

const STARTER: &str = include_str!("../fixtures/policy/starter.yaml");
const LOCALS: &str = include_str!("../fixtures/policy/locals.yaml");
const OUTSIDER: &str = include_str!("../fixtures/policy/outsider.yaml");
const RULE_OBSERVE: &str = include_str!("../fixtures/policy/rule_observe.yaml");
const REVIEWER_POLICY: &str = include_str!("../fixtures/policy/reviewer.yaml");
const SOLO_AUTO_MERGE: &str = include_str!("../fixtures/policy/solo_auto_merge.yaml");
const NEUTRAL: &str = include_str!("../fixtures/policy/neutral.yaml");
const BOTH_KEYS: &str = "rules[0].verdict: `ai_review` and `claude` are one key: write only one";
const SEATS_BESIDE_BLOCKS_NEUTRAL: &str =
    "rules[0].verdict: `seats` is refused beside `ai_review: blocks`";
const BAD_NEUTRAL: &str = "rules[0].verdict: `ai_review` is `approves`, `comments` or `blocks`";
const HEADER: &str = "version: 1\nrules:\n";
const RULE: &str = "  - { purpose: p, paths: [\"**\"], verdict: { ai_review: comments } }\n";
const SEATS_BESIDE_BLOCKS: &str = "rules[0].verdict: `seats` is refused beside `claude: blocks`";
const BAD_VERDICT: &str = "rules[0].verdict: `claude` is `approves`, `comments` or `blocks`";

fn refused(rules: &str) -> PolicyError {
    parse_policy(&format!("{HEADER}{rules}")).expect_err("policy is refused")
}

#[test]
fn reads_the_starter_policy() {
    let policy = parse_policy(STARTER).expect("starter parses");
    assert_eq!(policy.mode, PolicyMode::Observe);
    assert_eq!(policy.rules.len(), 2);
    let first = &policy.rules[0];
    assert_eq!(first.paths, vec!["**".to_string()]);
    assert_eq!(first.mode, PolicyMode::Observe);
    assert_eq!(first.condition, PolicyCondition::Literal(true));
    let verdict = first.verdict.as_ref().expect("verdict");
    assert_eq!(verdict.ai_review, AiReviewVerdict::Comments);
    assert_eq!(
        verdict.seats,
        vec![SeatSet {
            count: 2,
            from: vec![PEOPLE_HUMANS.to_string()]
        }]
    );
    let overridden = first.overrides[0]
        .verdict
        .as_ref()
        .expect("override verdict");
    assert_eq!(overridden.ai_review, AiReviewVerdict::Approves);
    assert_eq!(overridden.seats[0].count, 1);
}

#[test]
fn resolves_locals_and_use() {
    let policy = parse_policy(LOCALS).expect("locals parse");
    let verdict = policy.rules[0]
        .verdict
        .as_ref()
        .expect("verdict copied by use");
    assert_eq!(verdict.seats.len(), 2);
    assert_eq!(
        verdict.seats[0],
        SeatSet {
            count: 2,
            from: vec![PEOPLE_HUMANS.to_string()]
        }
    );
    assert_eq!(
        verdict.seats[1],
        SeatSet {
            count: 1,
            from: vec!["acme/payments".to_string(), "!pr/authors".to_string()]
        }
    );
}

#[test]
fn reads_seat_sets_advisory_and_a_rule_mode() {
    let outsider = parse_policy(OUTSIDER).expect("outsider parses");
    assert_eq!(outsider.mode, PolicyMode::Enforce);
    let seats = &outsider.rules[0].verdict.as_ref().expect("verdict").seats;
    assert_eq!(
        seats[0].from,
        vec![PEOPLE_HUMANS.to_string(), "!pr/authors".to_string()]
    );
    let observed = parse_policy(RULE_OBSERVE).expect("rule mode parses");
    assert_eq!(observed.mode, PolicyMode::Enforce);
    assert_eq!(observed.rules[0].mode, PolicyMode::Observe);
    assert_eq!(observed.rules[1].mode, PolicyMode::Enforce);
}

#[test]
fn zero_seats_is_an_empty_list() {
    let policy = parse_policy(&format!(
        "{HEADER}  - {{ purpose: \"p\", paths: [\"**\"], verdict: {{ claude: approves, seats: 0 }} }}\n"
    ))
    .expect("parses");
    assert!(policy.rules[0]
        .verdict
        .as_ref()
        .expect("verdict")
        .seats
        .is_empty());
}

#[test]
fn refuses_an_unknown_key_anywhere() {
    assert_eq!(
        parse_policy("version: 1\nrules: []\nmodes: observe\n"),
        Err(PolicyError::UnknownKey {
            at: "policy".to_string(),
            key: "modes".to_string()
        })
    );
    assert!(matches!(
        refused("  - { purpose: \"p\", paths: [\"**\"], verdict: { claude: comments }, when: \"true\" }\n"),
        PolicyError::UnknownKey { key, .. } if key == "when"
    ));
    assert!(matches!(
        refused("  - { purpose: \"p\", paths: [\"**\"], verdict: { claude: comments, seat: 1 } }\n"),
        PolicyError::UnknownKey { key, .. } if key == "seat"
    ));
}

#[test]
fn refuses_bad_values() {
    let cases = [
        "  - { paths: [\"**\"], verdict: { claude: comments } }\n",
        "  - { purpose: \"p\", verdict: { claude: comments } }\n",
        "  - { purpose: \"p\", paths: [\"**\"] }\n",
        "  - { purpose: \"p\", paths: [\"!docs/**\"], verdict: { claude: comments } }\n",
        "  - { purpose: \"p\", paths: [\"infra/\"], verdict: { claude: comments } }\n",
        "  - { purpose: \"p\", paths: [\"**\"], verdict: { claude: merges } }\n",
        "  - { purpose: \"p\", paths: [\"**\"], verdict: { claude: blocks, seats: 1 } }\n",
        "  - { purpose: \"p\", paths: [\"**\"], verdict: { claude: comments, seats: 17 } }\n",
        "  - { purpose: \"p\", paths: [\"**\"], verdict: { claude: comments, seats: [{ count: 0, from: humans }] } }\n",
        "  - { purpose: \"p\", paths: [\"**\"], verdict: { claude: comments }, mode: watch }\n",
        "  - { purpose: \"p\", paths: [\"**\"], verdict: { claude: comments }, nested: merge }\n",
        "  - { purpose: \"p\", paths: [\"**\"], verdict: { claude: comments }, if: \"pr/base <\" }\n",
        "  - { purpose: \"p\", paths: [\"**\"], verdict: { claude: comments }, override: [{ verdict: { claude: approves } }] }\n",
        "  - { purpose: \"p\", paths: [\"**\"], verdict: { claude: comments }, override: [{ if: \"true\" }] }\n",
        "  - { purpose: \"p\", paths: [\"**\"], use: [\"@missing\"] }\n",
    ];
    for rules in cases {
        assert!(
            parse_policy(&format!("{HEADER}{rules}")).is_err(),
            "{rules}"
        );
    }
}

#[test]
fn refuses_a_wrong_version_no_rule_and_a_second_document() {
    assert!(parse_policy("version: 2\nrules: []\n").is_err());
    assert!(matches!(
        parse_policy("version: 1\nrules: []\n"),
        Err(PolicyError::Missing { key, .. }) if key == KEY_RULES
    ));
    assert!(matches!(
        parse_policy(&format!("{STARTER}---\n{STARTER}")),
        Err(PolicyError::Yaml(_))
    ));
}

#[test]
fn refuses_locals_that_refer_to_each_other() {
    let policy = "version: 1\nlocals: { a: \"@b\", b: \"@a\" }\nrules:\n  - { purpose: \"p\", paths: [\"**\"], verdict: \"@a\" }\n";
    assert!(matches!(
        parse_policy(policy),
        Err(PolicyError::Invalid { .. })
    ));
}

fn verdict_of(spelling: &str) -> AiReviewVerdict {
    let rules = format!("  - {{ purpose: \"p\", paths: [\"**\"], verdict: {{ {spelling} }} }}\n");
    let policy = parse_policy(&format!("{HEADER}{rules}")).expect("policy parses");
    policy.rules[0].verdict.as_ref().expect("verdict").ai_review
}

#[test]
fn every_claude_form_is_read() {
    assert_eq!(verdict_of("claude: approves"), AiReviewVerdict::Approves);
    assert_eq!(verdict_of("claude: comments"), AiReviewVerdict::Comments);
    assert_eq!(verdict_of("claude: blocks"), AiReviewVerdict::Blocks);
    assert_eq!(verdict_of("seats: 1"), AiReviewVerdict::Comments);
}

#[test]
fn seats_beside_blocks_and_a_bad_value_say_why() {
    assert_eq!(
        refused("  - { purpose: \"p\", paths: [\"**\"], verdict: { claude: blocks, seats: 1 } }\n")
            .to_string(),
        SEATS_BESIDE_BLOCKS
    );
    assert_eq!(
        refused("  - { purpose: \"p\", paths: [\"**\"], verdict: { claude: merges } }\n")
            .to_string(),
        BAD_VERDICT
    );
}

#[test]
fn the_neutral_key_reads_like_the_legacy_one() {
    assert_eq!(verdict_of("ai_review: approves"), AiReviewVerdict::Approves);
    assert_eq!(verdict_of("ai_review: comments"), AiReviewVerdict::Comments);
    assert_eq!(verdict_of("ai_review: blocks"), AiReviewVerdict::Blocks);
    let neutral = parse_policy(NEUTRAL).expect("neutral parses");
    let legacy = parse_policy(include_str!("../fixtures/policy/solo.yaml")).expect("solo parses");
    assert_eq!(neutral.rules[0].verdict, legacy.rules[0].verdict);
    assert_eq!(neutral.rules[0].overrides, legacy.rules[0].overrides);
}

#[test]
fn the_neutral_key_keeps_the_legacy_validation_and_both_spellings_clash() {
    assert_eq!(
        refused(
            "  - { purpose: \"p\", paths: [\"**\"], verdict: { ai_review: blocks, seats: 1 } }\n"
        )
        .to_string(),
        SEATS_BESIDE_BLOCKS_NEUTRAL
    );
    assert_eq!(
        refused("  - { purpose: \"p\", paths: [\"**\"], verdict: { ai_review: merges } }\n")
            .to_string(),
        BAD_NEUTRAL
    );
    assert_eq!(
        refused("  - { purpose: \"p\", paths: [\"**\"], verdict: { ai_review: approves, claude: approves } }\n")
            .to_string(),
        BOTH_KEYS
    );
}

#[test]
fn a_policy_without_the_block_has_the_default_reviewer() {
    let policy = parse_policy(STARTER).expect("starter parses");
    assert_eq!(policy.reviewer, AiReviewer::default());
}

#[test]
fn the_block_is_read_with_logins_normalised_like_accounts_and_deduplicated() {
    let policy = parse_policy(REVIEWER_POLICY).expect("block parses");
    let reviewer = policy.reviewer;
    assert_eq!(
        reviewer.logins,
        vec!["Acme".to_string(), "Gamma-Bot".to_string()]
    );
    assert_eq!(reviewer.name, "Gamma");
    assert_eq!(reviewer.code_review_check, "gamma/review");
    assert_eq!(reviewer.diff_check, "gamma/diff");
    assert!(reviewer.has_login("acme"));
    assert!(reviewer.is(&PolicyAccount::new("ACME[bot]", true)));
}

#[test]
fn a_partial_block_keeps_the_default_names() {
    let policy = parse_policy(&format!(
        "version: 1\nai_reviewer: {{ logins: [gamma] }}\nrules:\n{RULE}"
    ))
    .expect("partial block parses");
    let defaults = AiReviewer::default();
    assert_eq!(policy.reviewer.logins, vec!["gamma".to_string()]);
    assert_eq!(policy.reviewer.name, defaults.name);
    assert_eq!(
        policy.reviewer.code_review_check,
        defaults.code_review_check
    );
    assert_eq!(policy.reviewer.diff_check, defaults.diff_check);
}

#[test]
fn a_bad_reviewer_block_refuses_the_whole_policy_and_names_the_key() {
    let cases = [
        ("claude", "ai_reviewer: a map is expected"),
        ("{ nam: x, logins: [a] }", "ai_reviewer: unknown key `nam`"),
        ("{ name: Gamma }", "ai_reviewer: missing `logins`"),
        ("{ logins: [] }", "ai_reviewer.logins: at least one login"),
        (
            "{ logins: [\" \"] }",
            "ai_reviewer.logins: a login is not empty",
        ),
        (
            "{ logins: [\"[bot]\"] }",
            "ai_reviewer.logins: a login is not empty",
        ),
        ("{ logins: 5 }", "ai_reviewer.logins: a list of text"),
        (
            "{ logins: [a], name: \" \" }",
            "ai_reviewer.name: text is not empty",
        ),
        (
            "{ logins: [a], diff_check: 3 }",
            "ai_reviewer.diff_check: text is expected",
        ),
        (
            "{ logins: [a], code_review_check: \"\" }",
            "ai_reviewer.code_review_check: text is not empty",
        ),
    ];
    for (block, expected) in cases {
        let error = parse_policy(&format!("version: 1\nai_reviewer: {block}\nrules:\n{RULE}"))
            .expect_err(block)
            .to_string();
        assert!(error.contains(expected), "{block}: {error}");
    }
}

#[test]
fn the_decisions_table_is_read_from_the_fixture() {
    let policy = parse_policy(SOLO_AUTO_MERGE).expect("fixture parses");
    assert_eq!(policy.decisions.len(), 15);
    assert_eq!(policy.decisions["format.bloquant"], "fix");
    assert_eq!(policy.decisions["drawing.majeur"], "accept");
    assert_eq!(policy.decisions["spec.majeur"], "ask");
}

#[test]
fn a_bad_decision_value_refuses_the_file() {
    let text = format!(
        "{HEADER}{RULE}decisions:
  format.bloquant: maybe
"
    );
    let error = parse_policy(&text).expect_err("policy is refused");
    assert_eq!(
        error.to_string(),
        "decisions.format.bloquant: the value is one of fix, ask, accept"
    );
}

#[test]
fn a_policy_without_decisions_has_an_empty_table() {
    assert!(parse_policy(STARTER)
        .expect("starter parses")
        .decisions
        .is_empty());
}
