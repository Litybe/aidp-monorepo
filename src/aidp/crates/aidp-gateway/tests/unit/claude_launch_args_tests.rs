use super::*;
use crate::models::constants::claude_permissions::{PROMPT_TOOL_FLAG, STDIO};
use crate::models::constants::launch_policy::STRICT_MCP_FLAG;
use crate::models::constants::session_profile::{
    ADD_DIR_FLAG, ALLOWED_TOOLS_FLAG, ASK_USER_QUESTION_TOOL, DISALLOWED_TOOLS_FLAG,
};
use crate::models::enums::SessionProfile;
use crate::models::session_permissions::SessionPermissions;
use serde::Deserialize;
use std::path::PathBuf;

const AUTONOMOUS_FIXTURE: &str = include_str!("../fixtures/claude_argv/autonomous_session.json");
const PR_FIX_FIXTURE: &str = include_str!("../fixtures/claude_argv/autonomous_pr_fix_session.json");
const BYPASS_MODE: &str = "bypassPermissions";
const DEFAULT_MODE: &str = "default";
const DONT_ASK_MODE: &str = "dontAsk";
const MODEL: &str = "opus";
const EFFORT: &str = "high";
const RESUME_ID: &str = "6f1d1b52-0f34-4c63-9a57-1d2a3c4b5e60";
const RAG_TOOL: &str = "mcp__rag__rag_search";
const RUN_DIR: &str = "run-dir";
const VAULT_DIR: &str = "vault";
const PERSONA: &str = "Be terse.";
const SHELL_PREFIX: &str = "git push";
const SHELL_RULE: &str = "Bash(git push:*)";
const RTK_RULE: &str = "Bash(rtk git push:*)";
const BUDGET: f64 = 5.0;
const BUDGET_ARGUMENT: &str = "5";

#[derive(Deserialize)]
struct PrFixFixture {
    branch: String,
    launch_tail: Vec<String>,
}

#[derive(Deserialize)]
struct AutonomousFixture {
    launch_tail: Vec<String>,
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| item.to_string()).collect()
}

fn expected(mode: &str, rest: Vec<String>) -> Vec<String> {
    let mut args: Vec<String> = BASE_CLAUDE_ARGS.iter().map(|arg| arg.to_string()).collect();
    args.push(mode.to_string());
    args.extend(rest);
    args
}

fn autonomous_spec(branch: Option<&str>, ask_questions: bool) -> AgentSpec {
    AgentSpec {
        permission_mode: Some(BYPASS_MODE.to_string()),
        permission_policy: PermissionPolicy::Bypass,
        denied_tools: SessionProfile::Autonomous.denied_tools(ask_questions),
        push_branch: SessionProfile::Autonomous
            .push_branch(branch)
            .expect("branch"),
        ask_questions,
        ..AgentSpec::default()
    }
}

/// A prompt session: only the mode, prompts relayed over stdio.
#[test]
fn a_prompt_session_asks_the_mode_and_relays_prompts() {
    let spec = AgentSpec {
        permission_mode: Some(DEFAULT_MODE.to_string()),
        ..AgentSpec::default()
    };
    assert_eq!(
        claude_session_args(&spec).unwrap(),
        expected(DEFAULT_MODE, strings(&[PROMPT_TOOL_FLAG, STDIO]))
    );
}

/// Model, effort, budget and resume follow the mode in that order; an empty model or effort and a
/// null budget add nothing.
#[test]
fn model_effort_budget_and_resume_follow_the_mode_in_order() {
    let spec = AgentSpec {
        permission_mode: Some(BYPASS_MODE.to_string()),
        permission_policy: PermissionPolicy::Bypass,
        model: Some(MODEL.to_string()),
        effort: Some(EFFORT.to_string()),
        budget_usd: Some(BUDGET),
        session_id: Some(RESUME_ID.to_string()),
        ..AgentSpec::default()
    };
    assert_eq!(
        claude_session_args(&spec).unwrap(),
        expected(
            BYPASS_MODE,
            strings(&[
                "--model",
                MODEL,
                "--effort",
                EFFORT,
                "--max-budget-usd",
                BUDGET_ARGUMENT,
                "--resume",
                RESUME_ID
            ])
        )
    );
    let empty = AgentSpec {
        permission_mode: Some(BYPASS_MODE.to_string()),
        permission_policy: PermissionPolicy::Bypass,
        model: Some(String::new()),
        effort: Some(String::new()),
        budget_usd: Some(0.0),
        ..AgentSpec::default()
    };
    assert_eq!(
        claude_session_args(&empty).unwrap(),
        expected(BYPASS_MODE, Vec::new())
    );
}

/// A headless launch: dontAsk, the directories, the persona with the guidance, strict MCP, then the
/// shell rules in a trailing deny group, and no prompt relay.
#[test]
fn a_headless_launch_puts_the_host_rules_after_strict_mcp() {
    let spec = AgentSpec {
        permission_mode: Some(DONT_ASK_MODE.to_string()),
        permission_policy: PermissionPolicy::Headless,
        strict_mcp_config: Some(true),
        denied_shell_commands: strings(&[SHELL_PREFIX]),
        add_dirs: vec![PathBuf::from(RUN_DIR), PathBuf::from(VAULT_DIR)],
        persona: Some(PERSONA.to_string()),
        ..AgentSpec::default()
    };
    let args = claude_session_args(&spec).unwrap();
    let guidance = headless_persona(Some(PERSONA), true).unwrap();
    let mut rest = strings(&[ADD_DIR_FLAG, RUN_DIR, VAULT_DIR, PERSONA_FLAG]);
    rest.extend([guidance, STRICT_MCP_FLAG.to_string()]);
    rest.push(DISALLOWED_TOOLS_FLAG.to_string());
    rest.extend(strings(&[SHELL_RULE, RTK_RULE]));
    rest.extend(
        crate::models::constants::launch_policy::HEADLESS_DENIED_COMMANDS
            .iter()
            .flat_map(|command| {
                [
                    format!("Bash({command}:*)"),
                    format!("Bash(rtk {command}:*)"),
                ]
            }),
    );
    assert_eq!(args, expected(DONT_ASK_MODE, rest));
}

/// An autonomous launch of a push-branch session, with every option: the argv is the former tail
/// recorded in the fixture, then the extra allowed tools, then the directories.
#[test]
fn an_autonomous_push_branch_launch_renders_the_former_tail() {
    let fixture: PrFixFixture = serde_json::from_str(PR_FIX_FIXTURE).unwrap();
    let mut spec = autonomous_spec(Some(&fixture.branch), false);
    spec.model = Some(MODEL.to_string());
    spec.effort = Some(EFFORT.to_string());
    spec.budget_usd = Some(BUDGET);
    spec.session_id = Some(RESUME_ID.to_string());
    spec.allowed_tools = strings(&[RAG_TOOL]);
    spec.add_dirs = vec![PathBuf::from(RUN_DIR), PathBuf::from(VAULT_DIR)];
    let mut rest = strings(&[
        "--model",
        MODEL,
        "--effort",
        EFFORT,
        "--max-budget-usd",
        BUDGET_ARGUMENT,
        "--resume",
        RESUME_ID,
    ]);
    rest.extend(fixture.launch_tail);
    rest.extend(strings(&[
        ALLOWED_TOOLS_FLAG,
        RAG_TOOL,
        ADD_DIR_FLAG,
        RUN_DIR,
        VAULT_DIR,
    ]));
    assert_eq!(
        claude_session_args(&spec).unwrap(),
        expected(BYPASS_MODE, rest)
    );
}

/// An autonomous launch without a push branch: the fixture tail, `AskUserQuestion` first.
#[test]
fn an_autonomous_launch_renders_the_former_tail() {
    let fixture: AutonomousFixture = serde_json::from_str(AUTONOMOUS_FIXTURE).unwrap();
    let spec = autonomous_spec(None, false);
    let mut rest = fixture.launch_tail;
    rest.extend(SessionPermissions::autonomous().deny);
    assert_eq!(
        claude_session_args(&spec).unwrap(),
        expected(BYPASS_MODE, rest)
    );
}

/// A stage that may ask drops the `AskUserQuestion` disallow, keeps the rules and relays prompts;
/// the host's shell rules join the tail group, before the directories.
#[test]
fn an_autonomous_launch_that_may_ask_relays_prompts_and_keeps_one_deny_group() {
    let mut spec = autonomous_spec(None, true);
    spec.denied_shell_commands = strings(&[SHELL_PREFIX]);
    spec.add_dirs = vec![PathBuf::from(RUN_DIR)];
    let mut rest = vec![DISALLOWED_TOOLS_FLAG.to_string()];
    rest.extend(SessionPermissions::autonomous().deny);
    rest.extend(strings(&[SHELL_RULE, RTK_RULE, ADD_DIR_FLAG, RUN_DIR]));
    rest.extend(strings(&[PROMPT_TOOL_FLAG, STDIO]));
    let args = claude_session_args(&spec).unwrap();
    assert_eq!(args, expected(BYPASS_MODE, rest));
    assert!(!args.contains(&ASK_USER_QUESTION_TOOL.to_string()));
}

/// The pre-approved tools alone make one `--allowedTools` flag; none makes no flag.
#[test]
fn allowed_tools_make_one_flag_only_when_present() {
    let mut spec = AgentSpec {
        permission_mode: Some(BYPASS_MODE.to_string()),
        permission_policy: PermissionPolicy::Bypass,
        ..AgentSpec::default()
    };
    assert!(!claude_session_args(&spec)
        .unwrap()
        .contains(&ALLOWED_TOOLS_FLAG.to_string()));
    spec.allowed_tools = strings(&[RAG_TOOL]);
    assert_eq!(
        claude_session_args(&spec).unwrap(),
        expected(BYPASS_MODE, strings(&[ALLOWED_TOOLS_FLAG, RAG_TOOL]))
    );
}

/// A push branch the profile would refuse is refused again at launch.
#[test]
fn an_invalid_push_branch_is_refused_at_launch() {
    let spec = AgentSpec {
        push_branch: Some("-x".to_string()),
        ..AgentSpec::default()
    };
    assert!(matches!(
        claude_session_args(&spec),
        Err(AgentError::Config(_))
    ));
}
