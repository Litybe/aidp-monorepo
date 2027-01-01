use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use aidp_agents::{
    models::{
        agent_spec::AgentSpec,
        enums::{agent_error::AgentError, permission_mode::PermissionMode},
    },
    UnenforcedRules,
};

use aidp_provider_stdio::launch::{check_launch, process_spec, with_denied_mcp_note};

use super::{antigravity_args, antigravity_prompt};
use crate::models::constants::antigravity_launch::LAUNCH_POLICY;

const UPDATE_ENV: &str = "UPDATE_GOLDEN";
const MATRIX_FIXTURE: &str = "tests/fixtures/antigravity_argv/launch_matrix.json";
const MODEL: &str = "pro";
const SESSION_ID: &str = "6f1d1b52-0f34-4c63-9a57-1d2a3c4b5e60";
const PERSONA: &str = "You are the reviewer.";
const PROMPT: &str = "Review the diff.";
const FIXED_ARGUMENT: &str = "--debug";
const PUSH_BRANCH: &str = "fix/pr-comments";
const PROGRAM: &str = "/opt/agy/bin/agy";
const WORK_DIR: &str = "/work/project";

fn spec(mode: PermissionMode) -> AgentSpec {
    AgentSpec {
        permission_mode: mode,
        work_dir: PathBuf::from(WORK_DIR),
        ..AgentSpec::default()
    }
}

fn validate_launch(spec: &AgentSpec, unenforced: UnenforcedRules) -> Result<(), AgentError> {
    check_launch(spec, unenforced, &LAUNCH_POLICY)
}

fn unenforced_restrictions(spec: &AgentSpec) -> Vec<String> {
    aidp_provider_stdio::launch::unenforced_restrictions(spec, &LAUNCH_POLICY)
}

fn refusal(spec: &AgentSpec, unenforced: UnenforcedRules) -> String {
    match validate_launch(spec, unenforced) {
        Err(AgentError::InvalidReply(message)) => message,
        other => panic!("expected a config refusal, got {other:?}"),
    }
}

/// The argv is always autonomous, in a fixed order, with `-p=` last.
#[test]
fn minimal_argv_is_autonomous_and_reads_the_prompt_from_stdin() {
    let expected = [
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        "--disable-slash-commands",
        "--dangerously-skip-permissions",
        "-p=",
    ];
    for mode in PermissionMode::ALL {
        assert_eq!(
            antigravity_args(&spec(mode), &[], None),
            expected,
            "{mode:?}"
        );
    }
}

/// The entry's arguments come first, the model, the conversation and one `--add-dir` per directory follow.
#[test]
fn model_conversation_directories_and_fixed_arguments() {
    let mut launch = spec(PermissionMode::Bypass);
    launch.model = Some(MODEL.to_string());
    launch.add_dirs = vec![PathBuf::from("/runs/one"), PathBuf::from("/vault")];
    assert_eq!(
        antigravity_args(&launch, &[FIXED_ARGUMENT.to_string()], Some(SESSION_ID)),
        [
            FIXED_ARGUMENT,
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
            "--disable-slash-commands",
            "--dangerously-skip-permissions",
            "--model",
            MODEL,
            "--conversation",
            SESSION_ID,
            "--add-dir",
            "/runs/one",
            "--add-dir",
            "/vault",
            "-p=",
        ]
    );
}

/// New: a spend cap and a tool allowlist are restrictions the CLI cannot honour: refused by
/// default naming the key, launched and listed (so recorded as warnings) under the opt-in.
#[test]
fn a_budget_cap_and_a_tool_allowlist_are_refused_unless_the_entry_allows_them() {
    let budget = AgentSpec {
        max_budget_usd: Some(5.0),
        ..spec(PermissionMode::Bypass)
    };
    let allowlist = AgentSpec {
        allowed_tools: vec!["Read".to_string()],
        ..spec(PermissionMode::Bypass)
    };
    for (launch, expected) in [(budget, "max_budget_usd"), (allowlist, "allowed_tools")] {
        let message = refusal(&launch, UnenforcedRules::Refuse);
        assert!(message.contains(expected) && message.contains("unenforced_rules"));
        assert!(validate_launch(&launch, UnenforcedRules::Allow).is_ok());
        let rules = unenforced_restrictions(&launch);
        assert_eq!(rules.len(), 1);
        assert!(rules[0].contains(expected));
    }
}

/// New: `auto` and an autonomous launch are never refused: the CLI always skips permissions.
#[test]
fn auto_mode_and_autonomous_launches_are_not_refused() {
    let launch = AgentSpec {
        autonomous: true,
        allowed_push_branch: Some(PUSH_BRANCH.to_string()),
        ..spec(PermissionMode::Auto)
    };
    assert!(validate_launch(&launch, UnenforcedRules::Refuse).is_ok());
    let rules = unenforced_restrictions(&launch);
    assert_eq!(rules.len(), 1);
    assert!(rules[0].contains("autonomous deny list"));
    assert!(unenforced_restrictions(&spec(PermissionMode::Bypass)).is_empty());
}

/// New: the server the host adds itself (`rag`) is dropped with a notice and never refuses the
/// launch; an empty server list asks for nothing; what the user asked for stays refused.
#[test]
fn the_host_added_mcp_server_is_dropped_with_a_notice() {
    let added = AgentSpec {
        additional_mcp_configuration: Some(Default::default()),
        mcp_servers: Some(Vec::new()),
        ..spec(PermissionMode::Bypass)
    };
    assert!(validate_launch(&added, UnenforcedRules::Refuse).is_ok());
    let rules = unenforced_restrictions(&added);
    assert_eq!(rules.len(), 1);
    assert!(rules[0].contains("`rag`"));
    let asked = AgentSpec {
        mcp_configuration: Some(Default::default()),
        ..spec(PermissionMode::Bypass)
    };
    for unenforced in [UnenforcedRules::Refuse, UnenforcedRules::Allow] {
        assert!(!refusal(&asked, unenforced).is_empty());
    }
}

/// The stdin is one newline-terminated JSON `user` event; the persona leads the content.
#[test]
fn the_prompt_is_one_json_user_event_line() {
    let line = |content: &str| {
        serde_json::json!({"event": "user", "message": {"content": content}}).to_string() + "\n"
    };
    assert_eq!(antigravity_prompt(None, PROMPT), line(PROMPT));
    assert_eq!(antigravity_prompt(Some("  "), PROMPT), line(PROMPT));
    assert_eq!(
        antigravity_prompt(Some(PERSONA), PROMPT),
        line(&format!("{PERSONA}\n\n{PROMPT}"))
    );
}

/// Port of THEIRS `mcp_definitions_and_deny_rules_are_refused`, plus the OURS MCP fields.
#[test]
fn mcp_configuration_and_deny_rules_are_always_refused() {
    let mut denied_shell = spec(PermissionMode::Default);
    denied_shell.denied_shell_commands = vec!["rm".to_string()];
    let mut strict = spec(PermissionMode::Default);
    strict.strict_mcp_config = Some(true);
    let mut servers = spec(PermissionMode::Default);
    servers.mcp_servers = Some(vec![serde_json::json!({"name": "x"})]);
    for launch in [denied_shell, strict, servers] {
        for unenforced in [UnenforcedRules::Refuse, UnenforcedRules::Allow] {
            assert!(!refusal(&launch, unenforced).is_empty());
        }
    }
}

/// Denied MCP tools never refuse: they are an unenforced rule and a line of the prompt.
#[test]
fn denied_mcp_tools_are_accepted_and_put_in_the_prompt() {
    let mut launch = spec(PermissionMode::Default);
    launch
        .denied_mcp_tools
        .insert("unity-mcp".to_string(), vec!["*".to_string()]);
    for unenforced in [UnenforcedRules::Refuse, UnenforcedRules::Allow] {
        assert!(validate_launch(&launch, unenforced).is_ok());
    }
    assert_eq!(unenforced_restrictions(&launch).len(), 1);
    assert_eq!(
        with_denied_mcp_note(&launch, PROMPT),
        format!(
            "{PROMPT}

Do not use these MCP tools: unity-mcp (all tools)."
        )
    );
    launch
        .denied_mcp_tools
        .insert("rag".to_string(), vec!["a".to_string(), "b".to_string()]);
    assert!(with_denied_mcp_note(&launch, PROMPT).ends_with("rag (a, b), unity-mcp (all tools)."));
    assert_eq!(
        with_denied_mcp_note(&spec(PermissionMode::Default), PROMPT),
        PROMPT
    );
}

/// New: the process description runs the resolved program as given, piped, in its own group.
#[test]
fn the_process_description_is_exact_piped_and_grouped() {
    let env = BTreeMap::from([("GOOGLE_GENAI_USE_GCA".to_string(), "true".to_string())]);
    let removed = [
        "ANTHROPIC_API_KEY".to_string(),
        "GOOGLE_GENAI_USE_GCA".to_string(),
    ];
    let process = process_spec(
        Path::new(PROGRAM),
        Vec::new(),
        Path::new(WORK_DIR),
        &env,
        &removed,
    );
    assert_eq!(process.env_remove, ["ANTHROPIC_API_KEY"]);
    assert_eq!(process.program, PROGRAM);
    assert_eq!(process.cwd.as_deref(), Some(Path::new(WORK_DIR)));
    assert_eq!(process.envs, env);
    assert!(process.piped_stdin && process.piped_stdout && process.piped_stderr);
    assert!(process.owned_process_group && process.exact_program);
}

fn recorded(
    name: &str,
    launch: &AgentSpec,
    fixed: &[String],
    resume: Option<&str>,
) -> serde_json::Value {
    let process = process_spec(
        Path::new(PROGRAM),
        antigravity_args(launch, fixed, resume),
        &launch.work_dir,
        &launch.env,
        &[],
    );
    serde_json::json!({
        "case": name,
        "program": process.program,
        "args": process.args,
        "cwd": process.cwd,
        "envs": process.envs,
        "piped_stdin": process.piped_stdin,
        "piped_stdout": process.piped_stdout,
        "piped_stderr": process.piped_stderr,
        "owned_process_group": process.owned_process_group,
        "exact_program": process.exact_program,
    })
}

/// New characterization: the argv and the environment of a small launch matrix, pinned in a file.
#[test]
fn the_launch_matrix_is_stable() {
    let mut cases = vec![recorded(
        "minimal",
        &spec(PermissionMode::Default),
        &[],
        None,
    )];
    let mut full = spec(PermissionMode::Bypass);
    full.model = Some(MODEL.to_string());
    full.add_dirs = vec![PathBuf::from("/runs/one"), PathBuf::from("/vault")];
    full.env = BTreeMap::from([
        ("AIDP_RUN".to_string(), "run-1".to_string()),
        ("GOOGLE_GENAI_USE_GCA".to_string(), "true".to_string()),
    ]);
    cases.push(recorded(
        "model_resume_dirs_env_fixed_args",
        &full,
        &[FIXED_ARGUMENT.to_string()],
        Some(SESSION_ID),
    ));
    let cases = serde_json::Value::Array(cases);
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(MATRIX_FIXTURE);
    if std::env::var(UPDATE_ENV).is_ok() {
        std::fs::write(&path, serde_json::to_string_pretty(&cases).unwrap() + "\n").unwrap();
    }
    let expected: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(expected, cases);
}
