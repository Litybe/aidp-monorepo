use super::*;
use crate::models::constants::session_profile::{DENY_RULES, PERMISSIONS_FILE};
use crate::models::enums::permission_policy::PermissionPolicy;

const AUTONOMOUS_FIXTURE: &str = include_str!("../fixtures/claude_argv/autonomous_session.json");
const ENV_ENABLED: &str = "1";
const ENV_DISABLED: &str = "0";
const POLICY_KEY: &str = "policy";
const POLICY_ALLOW_WIRE: &str = "allow";

#[derive(Deserialize)]
struct AutonomousFixture {
    launch_tail: Vec<String>,
    permissions: SessionPermissions,
}

fn env_with(value: &str) -> BTreeMap<String, String> {
    BTreeMap::from([(AUTONOMOUS_ENV.to_string(), value.to_string())])
}

fn fixture() -> AutonomousFixture {
    serde_json::from_str(AUTONOMOUS_FIXTURE).expect("fixture parses")
}

#[test]
fn profile_is_autonomous_only_when_env_is_one() {
    assert_eq!(
        SessionProfile::from_env(&env_with(ENV_ENABLED)),
        SessionProfile::Autonomous
    );
    assert_eq!(
        SessionProfile::from_env(&env_with(ENV_DISABLED)),
        SessionProfile::Interactive
    );
    assert_eq!(
        SessionProfile::from_env(&BTreeMap::new()),
        SessionProfile::Interactive
    );
}

#[test]
fn interactive_denies_no_tool() {
    assert!(SessionProfile::Interactive.denied_tools(false).is_empty());
    assert!(SessionProfile::Interactive.denied_tools(true).is_empty());
}

/// The autonomous denies are `AskUserQuestion` then every deny rule of the fixture.
#[test]
fn autonomous_denied_tools_are_ask_user_question_then_the_deny_rules() {
    let loaded = fixture();
    let expected: Vec<String> = loaded
        .launch_tail
        .into_iter()
        .skip(1)
        .chain(loaded.permissions.deny)
        .collect();
    assert_eq!(SessionProfile::Autonomous.denied_tools(false), expected);
}

/// A session that may ask its owner keeps the deny rules but not the `AskUserQuestion` disallow.
#[test]
fn autonomous_sessions_that_may_ask_do_not_deny_ask_user_question() {
    let denied = SessionProfile::Autonomous.denied_tools(true);
    assert!(!denied.contains(&ASK_USER_QUESTION_TOOL.to_string()));
    assert_eq!(denied, SessionPermissions::autonomous().deny);
}

/// Every constant deny rule is denied.
#[test]
fn autonomous_denied_tools_contain_each_deny_rule() {
    let denied = SessionProfile::Autonomous.denied_tools(false);
    for rule in DENY_RULES {
        assert!(denied.contains(&rule.to_string()), "missing {rule}");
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
    SessionProfile::Autonomous
        .write_permissions(state_dir.path())
        .expect("write");
    let written: SessionPermissions = serde_json::from_str(
        &std::fs::read_to_string(state_dir.path().join(PERMISSIONS_FILE)).expect("read"),
    )
    .expect("parse");
    assert_eq!(written, fixture().permissions);
    assert_eq!(written.policy, PermissionPolicy::Allow);
}

const PR_FIX_FIXTURE: &str = include_str!("../fixtures/claude_argv/autonomous_pr_fix_session.json");
const INVALID_BRANCHES: &[&str] = &["", "a b", "a\tb", "a..b", "-x", "a*", "a)b"];
const OTHER_BRANCH: &str = "fix/x";

#[derive(Deserialize)]
struct PrFixFixture {
    branch: String,
    extra_deny: Vec<String>,
}

fn pr_fix_fixture() -> PrFixFixture {
    serde_json::from_str(PR_FIX_FIXTURE).expect("pr fix fixture parses")
}

#[test]
fn push_branch_permissions_add_the_fixture_deny_rules() {
    let loaded = pr_fix_fixture();
    let permissions = SessionProfile::Autonomous
        .permissions_for_push_branch(Some(&loaded.branch))
        .expect("permissions");
    let base = SessionPermissions::autonomous().deny;
    assert_eq!(permissions.deny[..base.len()], base[..]);
    assert_eq!(permissions.deny[base.len()..], loaded.extra_deny[..]);
}

#[test]
fn without_a_branch_permissions_equal_the_existing_fixture() {
    assert_eq!(
        SessionProfile::Autonomous
            .permissions_for_push_branch(None)
            .expect("permissions"),
        fixture().permissions
    );
    assert_eq!(
        SessionProfile::Autonomous
            .push_branch(None)
            .expect("branch"),
        None
    );
}

#[test]
fn invalid_push_branch_names_are_rejected() {
    for branch in INVALID_BRANCHES {
        assert!(
            SessionProfile::validate_push_branch(branch).is_err(),
            "accepted {branch:?}"
        );
        assert!(SessionProfile::push_branch_allow_rules(branch).is_err());
        assert!(SessionProfile::Autonomous
            .permissions_for_push_branch(Some(branch))
            .is_err());
    }
}

#[test]
fn only_an_autonomous_session_has_a_push_branch() {
    let loaded = pr_fix_fixture();
    assert_eq!(
        SessionProfile::Autonomous
            .push_branch(Some(&loaded.branch))
            .expect("branch"),
        Some(loaded.branch)
    );
    assert_eq!(
        SessionProfile::Interactive
            .push_branch(Some(OTHER_BRANCH))
            .expect("branch"),
        None
    );
    for branch in INVALID_BRANCHES {
        assert!(SessionProfile::Autonomous
            .push_branch(Some(branch))
            .is_err());
    }
}

#[test]
fn interactive_session_writes_no_permissions_file() {
    let state_dir = tempfile::tempdir().expect("tempdir");
    SessionProfile::Interactive
        .write_permissions(state_dir.path())
        .expect("write");
    assert!(!state_dir.path().join(PERMISSIONS_FILE).exists());
}
