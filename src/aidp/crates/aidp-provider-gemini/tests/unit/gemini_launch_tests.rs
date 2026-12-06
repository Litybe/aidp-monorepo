use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::models::constants::agentic_method::AGENTIC_METHOD;
use aidp_agents::{AgentError, AgentSpec, PermissionMode, UnenforcedRules};

use super::{
    gemini_args, gemini_first_persona, gemini_process_spec, gemini_prompt, unenforced_restrictions,
    validate_launch,
};

const UPDATE_ENV: &str = "UPDATE_GOLDEN";
const MATRIX_FIXTURE: &str = "tests/fixtures/gemini_argv/launch_matrix.json";
const MODEL: &str = "pro";
const SESSION_ID: &str = "6f1d1b52-0f34-4c63-9a57-1d2a3c4b5e60";
const PERSONA: &str = "You are the reviewer.";
const PROMPT: &str = "Review the diff.";
const FIXED_ARGUMENT: &str = "--debug";
const PUSH_BRANCH: &str = "fix/pr-comments";
const PROGRAM: &str = "/opt/gemini/bin/gemini";
const WORK_DIR: &str = "/work/project";

fn spec(mode: PermissionMode) -> AgentSpec {
    AgentSpec {
        permission_mode: mode,
        work_dir: PathBuf::from(WORK_DIR),
        ..AgentSpec::default()
    }
}

fn refusal(spec: &AgentSpec, unenforced: UnenforcedRules) -> String {
    match validate_launch(spec, unenforced) {
        Err(AgentError::Config(message)) => message,
        other => panic!("expected a config refusal, got {other:?}"),
    }
}

/// Port of THEIRS `minimal_argv_names_the_format_and_the_approval_mode`.
#[test]
fn minimal_argv_names_the_format_and_the_approval_mode() {
    assert_eq!(
        gemini_args(&spec(PermissionMode::AcceptEdits), &[], None),
        [
            "--output-format",
            "stream-json",
            "--approval-mode",
            "auto_edit"
        ]
    );
}

/// Port of THEIRS `permission_modes_map_to_approval_modes`, on the neutral modes.
#[test]
fn permission_modes_reach_the_approval_mode_flag() {
    let expected = [
        (PermissionMode::Default, "default"),
        (PermissionMode::DontAsk, "default"),
        (PermissionMode::AcceptEdits, "auto_edit"),
        (PermissionMode::Bypass, "yolo"),
        (PermissionMode::Auto, "yolo"),
        (PermissionMode::Plan, "plan"),
    ];
    for (mode, approval) in expected {
        assert_eq!(gemini_args(&spec(mode), &[], None)[3], approval, "{mode:?}");
    }
}

/// Port of THEIRS `model_resume_directories_and_fixed_arguments_follow`; OURS puts the entry's
/// arguments first, like every provider, and the resume id comes from the caller.
#[test]
fn model_resume_directories_and_fixed_arguments() {
    let mut launch = spec(PermissionMode::Bypass);
    launch.model = Some(MODEL.to_string());
    launch.add_dirs = vec![PathBuf::from("/runs/one"), PathBuf::from("/vault")];
    assert_eq!(
        gemini_args(&launch, &[FIXED_ARGUMENT.to_string()], Some(SESSION_ID)),
        [
            FIXED_ARGUMENT,
            "--output-format",
            "stream-json",
            "--approval-mode",
            "yolo",
            "--model",
            MODEL,
            "--resume",
            SESSION_ID,
            "--include-directories",
            "/runs/one,/vault",
        ]
    );
}

/// New: effort, questions and headless are preferences: no flag, no rule, no refusal.
#[test]
fn effort_questions_and_headless_change_no_flag_and_no_rule() {
    let plain = spec(PermissionMode::Bypass);
    let mut launch = plain.clone();
    launch.effort = Some("high".to_string());
    launch.ask_questions = true;
    launch.headless = true;
    launch.additional_allowed_tools = vec!["mcp__rag__rag_search".to_string()];
    assert_eq!(
        gemini_args(&launch, &[], None),
        gemini_args(&plain, &[], None)
    );
    assert!(unenforced_restrictions(&launch).is_empty());
    assert!(validate_launch(&launch, UnenforcedRules::Refuse).is_ok());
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

/// New: `auto` is a guarded unattended mode Gemini lacks: refused by default with advice to pick
/// `bypass` or `accept_edits`, run as `yolo` with a listed warning under the opt-in.
#[test]
fn the_auto_mode_is_refused_unless_the_entry_allows_it() {
    let launch = spec(PermissionMode::Auto);
    let message = refusal(&launch, UnenforcedRules::Refuse);
    assert!(message.contains("`bypass`") && message.contains("accept_edits"));
    assert!(validate_launch(&launch, UnenforcedRules::Allow).is_ok());
    assert_eq!(gemini_args(&launch, &[], None)[3], "yolo");
    assert!(unenforced_restrictions(&launch)[0].contains("`auto`"));
    assert!(validate_launch(&spec(PermissionMode::Bypass), UnenforcedRules::Refuse).is_ok());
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

/// Port of THEIRS `persona_is_prepended_to_the_prompt`.
#[test]
fn persona_is_prepended_to_the_prompt() {
    assert_eq!(gemini_prompt(None, PROMPT), PROMPT);
    assert_eq!(gemini_prompt(Some("  "), PROMPT), PROMPT);
    assert_eq!(
        gemini_prompt(Some(PERSONA), PROMPT),
        format!("{PERSONA}\n\n{PROMPT}")
    );
}

/// Port of THEIRS `mcp_definitions_and_deny_rules_are_refused`, plus the OURS MCP fields.
#[test]
fn mcp_configuration_and_deny_rules_are_always_refused() {
    let mut denied_shell = spec(PermissionMode::Default);
    denied_shell.denied_shell_commands = vec!["rm".to_string()];
    let mut denied_mcp = spec(PermissionMode::Default);
    denied_mcp
        .denied_mcp_tools
        .insert("rag".to_string(), vec!["*".to_string()]);
    let mut strict = spec(PermissionMode::Default);
    strict.strict_mcp_config = Some(true);
    let mut servers = spec(PermissionMode::Default);
    servers.mcp_servers = Some(vec![serde_json::json!({"name": "x"})]);
    for launch in [denied_shell, denied_mcp, strict, servers] {
        for unenforced in [UnenforcedRules::Refuse, UnenforcedRules::Allow] {
            assert!(!refusal(&launch, unenforced).is_empty());
        }
    }
}

/// Port of THEIRS `restrictions_are_refused_by_default_naming_the_rules_and_the_key`: the
/// autonomous profile and the push branch are named, the opt-in key is named.
#[test]
fn an_autonomous_launch_is_refused_by_default_naming_the_rules_and_the_key() {
    let launch = AgentSpec {
        autonomous: true,
        allowed_push_branch: Some(PUSH_BRANCH.to_string()),
        ..spec(PermissionMode::Bypass)
    };
    let message = refusal(&launch, UnenforcedRules::Refuse);
    for expected in ["autonomous deny list", PUSH_BRANCH, "unenforced_rules"] {
        assert!(
            message.contains(expected),
            "{expected} missing from {message}"
        );
    }
}

/// New: the opt-in lets the autonomous launch through and the provider lists what it skips; a
/// push branch outside an autonomous launch is no restriction (the gateway never sets it there).
#[test]
fn the_opt_in_launches_and_lists_the_unenforced_rules() {
    let launch = AgentSpec {
        autonomous: true,
        allowed_push_branch: Some(PUSH_BRANCH.to_string()),
        ..spec(PermissionMode::Bypass)
    };
    assert!(validate_launch(&launch, UnenforcedRules::Allow).is_ok());
    let rules = unenforced_restrictions(&launch);
    assert_eq!(rules.len(), 2);
    assert!(rules[1].ends_with(PUSH_BRANCH));
    let not_autonomous = AgentSpec {
        allowed_push_branch: Some(PUSH_BRANCH.to_string()),
        ..spec(PermissionMode::Bypass)
    };
    assert!(unenforced_restrictions(&not_autonomous).is_empty());
}

/// New: the process description runs the resolved program as given, piped, in its own group.
#[test]
fn the_process_description_is_exact_piped_and_grouped() {
    let env = BTreeMap::from([("GOOGLE_GENAI_USE_GCA".to_string(), "true".to_string())]);
    let removed = [
        "ANTHROPIC_API_KEY".to_string(),
        "GOOGLE_GENAI_USE_GCA".to_string(),
    ];
    let process = gemini_process_spec(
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
    let process = gemini_process_spec(
        Path::new(PROGRAM),
        gemini_args(launch, fixed, resume),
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
    let mut cases: Vec<serde_json::Value> = PermissionMode::ALL
        .into_iter()
        .map(|mode| recorded(mode.as_wire_str(), &spec(mode), &[], None))
        .collect();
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

#[test]
fn working_method_precedes_the_persona_on_a_fresh_first_turn_only() {
    let mut launch = spec(PermissionMode::Default);
    launch.persona = Some(PERSONA.to_string());
    assert_eq!(gemini_first_persona(&launch).as_deref(), Some(PERSONA));
    launch.agentic_method = true;
    let persona = gemini_first_persona(&launch);
    assert_eq!(
        persona.as_deref(),
        Some(
            format!(
                "{AGENTIC_METHOD}

{PERSONA}"
            )
            .as_str()
        )
    );
    let prompt = gemini_prompt(persona.as_deref(), PROMPT);
    assert!(prompt.find(AGENTIC_METHOD) < prompt.find(PERSONA));
    assert!(prompt.find(PERSONA) < prompt.find(PROMPT));
    launch.resume_session_id = Some(SESSION_ID.to_string());
    assert_eq!(gemini_first_persona(&launch).as_deref(), Some(PERSONA));
}
