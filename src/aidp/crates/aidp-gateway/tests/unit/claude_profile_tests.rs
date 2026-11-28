use super::*;
use crate::models::constants::claude_profile::{DENY_RULES, PERMISSIONS_FILE};
use crate::models::enums::permission_policy::PermissionPolicy;
use serde::Deserialize;

const AUTONOMOUS_FIXTURE: &str = include_str!("../fixtures/claude_argv/autonomous_session.json");
const ASK_USER_QUESTION: &str = "AskUserQuestion";
const BASE_ARG: &str = "-p";
const POLICY_KEY: &str = "policy";
const POLICY_ALLOW_WIRE: &str = "allow";

#[derive(Deserialize)]
struct AutonomousFixture {
    launch_tail: Vec<String>,
    permissions: SessionPermissions,
}

fn fixture() -> AutonomousFixture {
    serde_json::from_str(AUTONOMOUS_FIXTURE).expect("fixture parses")
}

/// An agent that may ask keeps `AskUserQuestion` allowed, the deny rules unchanged.
#[test]
fn autonomous_launch_tail_lets_a_questioning_agent_ask() {
    let tail = autonomous_tail(Vec::new(), true, None).expect("tail");
    assert!(!tail.contains(&ASK_USER_QUESTION.to_string()));
    assert_eq!(tail[1..], SessionPermissions::autonomous().deny[..]);
}

/// The autonomous tail disallows AskUserQuestion and every deny rule from the fixture.
#[test]
fn autonomous_launch_tail_disallows_ask_user_question_and_deny_rules() {
    let tail = autonomous_tail(vec![BASE_ARG.to_string()], false, None).expect("tail");
    let loaded = fixture();
    let expected: Vec<String> = std::iter::once(BASE_ARG.to_string())
        .chain(loaded.launch_tail)
        .chain(loaded.permissions.deny)
        .collect();
    assert_eq!(tail, expected);
}

/// Every constant deny rule reaches the launch tail.
#[test]
fn autonomous_launch_tail_contains_each_deny_rule() {
    let tail = autonomous_tail(Vec::new(), false, None).expect("tail");
    for rule in DENY_RULES {
        assert!(tail.contains(&rule.to_string()), "missing {rule}");
    }
}

#[test]
fn autonomous_permissions_match_fixture_and_never_ask() {
    let permissions = SessionPermissions::autonomous();
    assert_eq!(permissions, fixture().permissions);
    assert_ne!(permissions.policy, PermissionPolicy::Ask);
}

/// The policy serializes as its lowercase wire value.
#[test]
fn permissions_serialize_policy_as_allow() {
    let value = serde_json::to_value(SessionPermissions::autonomous()).expect("serialize");
    assert_eq!(value[POLICY_KEY], POLICY_ALLOW_WIRE);
}

#[test]
fn autonomous_session_writes_permissions_file_to_the_state_dir() {
    let state_dir = tempfile::tempdir().expect("tempdir");
    write_permissions(SessionProfile::Autonomous, state_dir.path()).expect("write");
    let written: SessionPermissions = serde_json::from_str(
        &std::fs::read_to_string(state_dir.path().join(PERMISSIONS_FILE)).expect("read"),
    )
    .expect("parse");
    assert_eq!(written, fixture().permissions);
    assert_eq!(written.policy, PermissionPolicy::Allow);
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
    let tail = autonomous_tail(Vec::new(), false, Some(&loaded.branch)).expect("tail");
    assert_eq!(tail, loaded.launch_tail);
}

#[test]
fn push_branch_permissions_add_the_fixture_deny_rules() {
    let loaded = pr_fix_fixture();
    let permissions = permissions_for_push_branch(Some(&loaded.branch)).expect("permissions");
    let base = SessionPermissions::autonomous().deny;
    assert_eq!(permissions.deny[..base.len()], base[..]);
    assert_eq!(permissions.deny[base.len()..], loaded.extra_deny[..]);
}

#[test]
fn without_a_branch_output_equals_the_existing_fixture() {
    let tail = autonomous_tail(Vec::new(), false, None).expect("tail");
    let loaded = fixture();
    let expected: Vec<String> = loaded
        .launch_tail
        .into_iter()
        .chain(loaded.permissions.deny)
        .collect();
    assert_eq!(tail, expected);
    assert_eq!(
        permissions_for_push_branch(None).expect("permissions"),
        fixture().permissions
    );
}

#[test]
fn invalid_push_branch_names_are_rejected() {
    for branch in INVALID_BRANCHES {
        assert!(validate_push_branch(branch).is_err(), "accepted {branch:?}");
        assert!(push_branch_allow_rules(branch).is_err());
        assert!(permissions_for_push_branch(Some(branch)).is_err());
    }
}

#[test]
fn interactive_session_writes_no_permissions_file() {
    let state_dir = tempfile::tempdir().expect("tempdir");
    write_permissions(SessionProfile::Interactive, state_dir.path()).expect("write");
    assert!(!state_dir.path().join(PERMISSIONS_FILE).exists());
}
