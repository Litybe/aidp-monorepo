use super::*;
use crate::claude_provider::claude_tail;
use crate::models::constants::claude_profile::DENY_RULES;
use aidp_agents::models::agent_spec::AgentSpec;
use serde::Deserialize;

const AUTONOMOUS_FIXTURE: &str = include_str!("../fixtures/claude_argv/autonomous_session.json");
const ASK_USER_QUESTION: &str = "AskUserQuestion";

#[derive(Deserialize)]
struct AutonomousFixture {
    launch_tail: Vec<String>,
    permissions: DeniedRules,
}

#[derive(Deserialize)]
struct DeniedRules {
    deny: Vec<String>,
}

/// The tail of an autonomous launch after its permission mode.
fn autonomous_tail(ask_questions: bool, branch: Option<&str>) -> Vec<String> {
    let spec = AgentSpec {
        autonomous: true,
        ..Default::default()
    };
    let rules = autonomous_rules(ask_questions, branch).expect("rules");
    claude_tail(&spec, &rules).split_off(1)
}

fn fixture() -> AutonomousFixture {
    serde_json::from_str(AUTONOMOUS_FIXTURE).expect("fixture parses")
}

/// An agent that may ask keeps `AskUserQuestion` allowed, the deny rules unchanged.
#[test]
fn autonomous_launch_tail_lets_a_questioning_agent_ask() {
    let tail = autonomous_tail(true, None);
    assert!(!tail.contains(&ASK_USER_QUESTION.to_string()));
    assert_eq!(tail[1..], fixture().permissions.deny[..]);
}

/// The autonomous tail disallows AskUserQuestion and every deny rule from the fixture.
#[test]
fn autonomous_launch_tail_disallows_ask_user_question_and_deny_rules() {
    let loaded = fixture();
    let expected: Vec<String> = loaded
        .launch_tail
        .into_iter()
        .chain(loaded.permissions.deny)
        .collect();
    assert_eq!(autonomous_tail(false, None), expected);
}

/// Every constant deny rule reaches the launch tail.
#[test]
fn autonomous_launch_tail_contains_each_deny_rule() {
    let tail = autonomous_tail(false, None);
    for rule in DENY_RULES {
        assert!(tail.contains(&rule.to_string()), "missing {rule}");
    }
}

const PR_FIX_FIXTURE: &str = include_str!("../fixtures/claude_argv/autonomous_pr_fix_session.json");
const INVALID_BRANCHES: &[&str] = &["", "a b", "a\tb", "a..b", "-x", "a*", "a)b"];

#[derive(Deserialize)]
struct PrFixFixture {
    branch: String,
    launch_tail: Vec<String>,
    extra_deny: Vec<String>,
}

fn pr_fix_fixture() -> PrFixFixture {
    serde_json::from_str(PR_FIX_FIXTURE).expect("pr fix fixture parses")
}

#[test]
fn push_branch_tail_matches_fixture() {
    let loaded = pr_fix_fixture();
    assert_eq!(
        autonomous_tail(false, Some(&loaded.branch)),
        loaded.launch_tail
    );
}

#[test]
fn push_branch_rules_add_the_fixture_deny_rules() {
    let loaded = pr_fix_fixture();
    let rules = autonomous_rules(true, Some(&loaded.branch)).expect("rules");
    let base = fixture().permissions.deny;
    assert_eq!(rules.deny[..base.len()], base[..]);
    assert_eq!(rules.deny[base.len()..], loaded.extra_deny[..]);
}

#[test]
fn invalid_push_branch_names_are_rejected() {
    for branch in INVALID_BRANCHES {
        assert!(validate_push_branch(branch).is_err(), "accepted {branch:?}");
        assert!(push_branch_allow_rules(branch).is_err());
        assert!(autonomous_rules(false, Some(branch)).is_err());
    }
}
