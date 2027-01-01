//! The `claude` command line of a PR fix launch.

use std::collections::BTreeMap;

use super::claude_argv_recorder::*;
use aidp_gateway_base::models::start_request::StartRequest;

const PR_FIX_FIXTURE: &str = "tests/fixtures/claude_argv/pr_fix.json";
const PR_FIX_BRANCH: &str = "fix/pr-7";
const DONT_ASK_MODE: &str = "dontAsk";

fn pr_fix_request(project_id: String) -> StartRequest {
    StartRequest {
        env: BTreeMap::from([
            (AUTONOMOUS_ENV.to_string(), "1".to_string()),
            (
                ALLOWED_PUSH_BRANCH_ENV.to_string(),
                PR_FIX_BRANCH.to_string(),
            ),
        ]),
        permission_mode: Some(DONT_ASK_MODE.to_string()),
        allowed_tools: crate::pr_fix::allowed_tools(),
        ..prompt_request(project_id)
    }
}

#[test]
fn it_pr_fix_launch_command_line_is_stable() {
    let recorded = record_launch("claude_argv_matrix_pr_fix", pr_fix_request);
    assert_matches_fixture(&recorded, PR_FIX_FIXTURE);
}

const HEAD_PUSH_COMMAND: &str = "git push origin fix/pr-7";
const OTHER_PUSH_COMMAND: &str = "git push origin other";
const BASH_RULE_OPEN: &str = "Bash(";
const BASH_RULE_CLOSE: &str = ")";
const RULE_WILDCARD: &str = "*";
const ALLOWED_TOOLS_FLAG: &str = "--allowedTools";
const FLAG_PREFIX: &str = "--";

/// Whether an allow rule `Bash(<prefix>*)` or `Bash(<command>)` covers `command`.
fn rule_permits(rule: &str, command: &str) -> bool {
    let Some(body) = rule
        .strip_prefix(BASH_RULE_OPEN)
        .and_then(|rest| rest.strip_suffix(BASH_RULE_CLOSE))
    else {
        return false;
    };
    match body.strip_suffix(RULE_WILDCARD) {
        Some(prefix) => command.starts_with(prefix),
        None => body == command,
    }
}

/// The rules of every `--allowedTools` group of `args`, one list per group.
fn allowed_tool_groups(args: &[String]) -> Vec<Vec<&str>> {
    let mut groups = Vec::new();
    let mut remaining = args.iter().map(String::as_str);
    while remaining.any(|argument| argument == ALLOWED_TOOLS_FLAG) {
        let group: Vec<&str> = remaining
            .clone()
            .take_while(|argument| !argument.starts_with(FLAG_PREFIX))
            .collect();
        remaining.nth(group.len().saturating_sub(1));
        groups.push(group);
    }
    groups
}

/// A PR fix launch lets the session push its head branch, in every allowed-tools group, and no other.
#[test]
fn it_pr_fix_allow_list_permits_the_head_branch_push_and_refuses_another_branch() {
    let recorded = record_launch("claude_argv_pr_fix_allow", pr_fix_request);
    let groups = allowed_tool_groups(&recorded.args);
    assert_eq!(groups.len(), 1, "{:?}", recorded.args);
    for group in groups {
        assert!(group
            .iter()
            .any(|rule| rule_permits(rule, HEAD_PUSH_COMMAND)));
        assert!(!group
            .iter()
            .any(|rule| rule_permits(rule, OTHER_PUSH_COMMAND)));
    }
}
