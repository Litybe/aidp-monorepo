use std::path::PathBuf;

use aidp_agents::{AgentError, AgentEvent, AgentProvider, AgentSpec, UnenforcedRules};
use aidp_core::process_runner::ScriptedProcessRunner;
use std::sync::Arc;

use super::{
    gemini_args, gemini_prompt, resolve_gemini_program, unenforced_restrictions, GeminiProvider,
};
use crate::models::constants::gemini::{GEMINI_BIN_ENV, LOG_PREFIX, UNENFORCED_RULES_KEY};

const MODEL: &str = "pro";
const SESSION_ID: &str = "6f1d1b52-0f34-4c63-9a57-1d2a3c4b5e60";
const PERSONA: &str = "You are the reviewer.";
const PROMPT: &str = "Review the diff.";
const FIXED_ARGUMENT: &str = "--debug";
const PROVIDER_ID: &str = "gemini";

fn spec(permission_mode: Option<&str>) -> AgentSpec {
    AgentSpec {
        permission_mode: permission_mode.map(str::to_string),
        prompt: PROMPT.to_string(),
        ..AgentSpec::default()
    }
}

/// Headless stream-json output and the approval mode of the permission mode, nothing else.
#[test]
fn minimal_argv_names_the_format_and_the_approval_mode() {
    assert_eq!(
        gemini_args(&spec(Some("acceptEdits")), &[]),
        [
            "--output-format",
            "stream-json",
            "--approval-mode",
            "auto_edit"
        ]
    );
}

/// Each aidp permission mode reaches `--approval-mode` through the shared mapping.
#[test]
fn permission_modes_map_to_approval_modes() {
    let expected = [
        (None, "default"),
        (Some("default"), "default"),
        (Some("dontAsk"), "default"),
        (Some("acceptEdits"), "auto_edit"),
        (Some("bypassPermissions"), "yolo"),
        (Some("auto"), "yolo"),
        (Some("plan"), "plan"),
    ];
    for (mode, approval) in expected {
        let args = gemini_args(&spec(mode), &[]);
        assert_eq!(args[3], approval, "{mode:?}");
    }
}

/// Model, resume id, extra directories and the entry's fixed arguments follow, in that order.
#[test]
fn model_resume_directories_and_fixed_arguments_follow() {
    let mut launch = spec(Some("bypassPermissions"));
    launch.model = Some(MODEL.to_string());
    launch.session_id = Some(SESSION_ID.to_string());
    launch.add_dirs = vec![PathBuf::from("/runs/one"), PathBuf::from("/vault")];
    assert_eq!(
        gemini_args(&launch, &[FIXED_ARGUMENT.to_string()]),
        [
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
            FIXED_ARGUMENT,
        ]
    );
}

/// The persona is prepended to the prompt; without one the prompt is sent as is.
#[test]
fn persona_is_prepended_to_the_prompt() {
    let mut launch = spec(None);
    assert_eq!(gemini_prompt(&launch), PROMPT);
    launch.persona = Some(PERSONA.to_string());
    assert_eq!(gemini_prompt(&launch), format!("{PERSONA}\n\n{PROMPT}"));
}

/// MCP definitions and deny rules cannot be honoured, so the launch is refused.
#[test]
fn mcp_definitions_and_deny_rules_are_refused() {
    let provider = GeminiProvider::new(
        Arc::new(ScriptedProcessRunner::new()),
        PROVIDER_ID,
        PROVIDER_ID,
        Vec::new(),
        UnenforcedRules::default(),
    );
    let mut denied_shell = spec(None);
    denied_shell.denied_shell_commands = vec!["rm".to_string()];
    let mut strict = spec(None);
    strict.strict_mcp_config = Some(true);
    for launch in [denied_shell, strict] {
        let error = provider.start(launch).err().expect("refused");
        assert!(matches!(error, AgentError::Config(_)));
    }
}

/// The provider answers to its configured id and declares what the CLI cannot do.
#[test]
fn capabilities_are_honest() {
    let provider = GeminiProvider::new(
        Arc::new(ScriptedProcessRunner::new()),
        PROVIDER_ID,
        PROVIDER_ID,
        Vec::new(),
        UnenforcedRules::default(),
    );
    let capabilities = provider.capabilities();
    assert_eq!(provider.id(), PROVIDER_ID);
    assert!(capabilities.resume && capabilities.structured_output);
    assert!(
        !capabilities.native_skills
            && !capabilities.hooks
            && !capabilities.permission_host
            && !capabilities.cost_reporting
    );
}

/// `AIDP_GEMINI_BIN` names the executable when it is an absolute path to a file.
#[test]
fn gemini_bin_override_is_used_when_it_is_a_file() {
    let workspace = aidp_testkit::TempWorkspace::new("gemini_bin_override");
    let binary = workspace.child("gemini-stub");
    std::fs::write(&binary, "").unwrap();
    let _guard = aidp_testkit::EnvGuard::set(GEMINI_BIN_ENV, binary.to_str().unwrap());
    assert_eq!(resolve_gemini_program().unwrap(), binary);
}

/// An override that is not a file is refused with a message naming the variable.
#[test]
fn gemini_bin_override_that_is_not_a_file_is_refused() {
    let workspace = aidp_testkit::TempWorkspace::new("gemini_bin_missing");
    let missing = workspace.child("absent");
    let _guard = aidp_testkit::EnvGuard::set(GEMINI_BIN_ENV, missing.to_str().unwrap());
    let error = resolve_gemini_program().unwrap_err().to_string();
    assert!(error.contains(GEMINI_BIN_ENV), "{error}");
}

const ASK_USER_QUESTION: &str = "AskUserQuestion";
const DENY_RULE: &str = "Bash(git push --force*)";
const OTHER_DENY_RULE: &str = "Read(~/.ssh/**)";
const PUSH_BRANCH: &str = "fix/pr-comments";
const ALLOWED_TOOL: &str = "mcp__rag__rag_search";
const EFFORT: &str = "high";
const BUDGET_USD: f64 = 5.0;
const RECEIVE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

fn provider_with(unenforced_rules: UnenforcedRules) -> GeminiProvider {
    GeminiProvider::new(
        Arc::new(ScriptedProcessRunner::new()),
        PROVIDER_ID,
        PROVIDER_ID,
        Vec::new(),
        unenforced_rules,
    )
}

fn restricted() -> AgentSpec {
    AgentSpec {
        denied_tools: vec![
            ASK_USER_QUESTION.to_string(),
            DENY_RULE.to_string(),
            OTHER_DENY_RULE.to_string(),
        ],
        push_branch: Some(PUSH_BRANCH.to_string()),
        ..spec(Some("bypassPermissions"))
    }
}

/// Effort, the USD budget, the pre-approved tools and the question capability change no flag.
#[test]
fn effort_budget_allowed_tools_and_questions_are_ignored() {
    let plain = spec(Some("bypassPermissions"));
    let mut launch = plain.clone();
    launch.effort = Some(EFFORT.to_string());
    launch.budget_usd = Some(BUDGET_USD);
    launch.allowed_tools = vec![ALLOWED_TOOL.to_string()];
    launch.ask_questions = true;
    assert_eq!(gemini_args(&launch, &[]), gemini_args(&plain, &[]));
    assert!(unenforced_restrictions(&launch).is_empty());
}

/// A launch with a deny rule or a push branch is refused by default, naming the rules and the key.
#[test]
fn restrictions_are_refused_by_default_naming_the_rules_and_the_key() {
    let provider = provider_with(UnenforcedRules::Refuse);
    let error = provider.start(restricted()).err().expect("refused");
    let AgentError::Config(message) = error else {
        panic!("expected a config error: {error:?}");
    };
    for expected in [
        DENY_RULE,
        OTHER_DENY_RULE,
        PUSH_BRANCH,
        UNENFORCED_RULES_KEY,
    ] {
        assert!(
            message.contains(expected),
            "{expected} missing from {message}"
        );
    }
    assert!(!message.contains(ASK_USER_QUESTION), "{message}");
}

/// The push-branch rule alone is a restriction too.
#[test]
fn a_push_branch_alone_is_refused() {
    let provider = provider_with(UnenforcedRules::Refuse);
    let launch = AgentSpec {
        push_branch: Some(PUSH_BRANCH.to_string()),
        ..spec(None)
    };
    assert!(matches!(
        provider.start(launch).err().expect("refused"),
        AgentError::Config(message) if message.contains(PUSH_BRANCH)
    ));
}

/// The `AskUserQuestion` disallow is satisfied by a runner with no permission host: no refusal.
#[test]
fn the_ask_user_question_disallow_alone_is_not_a_restriction() {
    let launch = AgentSpec {
        denied_tools: vec![ASK_USER_QUESTION.to_string()],
        ..spec(None)
    };
    assert!(unenforced_restrictions(&launch).is_empty());
    assert!(provider_with(UnenforcedRules::Refuse).start(launch).is_ok());
}

/// The opt-in launches and the session's first event is a log line listing the rules.
#[test]
fn the_opt_in_launches_with_a_warning_listing_the_rules() {
    let provider = provider_with(UnenforcedRules::Allow);
    let handle = provider.start(restricted()).expect("launched");
    let AgentEvent::Log { text: line } = handle
        .events()
        .recv_timeout(RECEIVE_TIMEOUT)
        .expect("event")
    else {
        panic!("the first event must be a log line");
    };
    assert!(line.starts_with(LOG_PREFIX), "{line}");
    for expected in [DENY_RULE, OTHER_DENY_RULE, PUSH_BRANCH] {
        assert!(line.contains(expected), "{expected} missing from {line}");
    }
}

/// A launch with nothing to enforce, on the opt-in provider, logs nothing before its events.
#[test]
fn the_opt_in_logs_nothing_without_restrictions() {
    let provider = provider_with(UnenforcedRules::Allow);
    let handle = provider.start(spec(None)).expect("launched");
    assert!(!matches!(
        handle
            .events()
            .recv_timeout(RECEIVE_TIMEOUT)
            .expect("event"),
        AgentEvent::Log { .. }
    ));
}

/// The MCP and shell rules stay refused on the opt-in provider.
#[test]
fn the_opt_in_does_not_lift_the_mcp_and_shell_refusals() {
    let provider = provider_with(UnenforcedRules::Allow);
    let mut launch = spec(None);
    launch.denied_shell_commands = vec!["rm".to_string()];
    assert!(matches!(
        provider.start(launch).err().expect("refused"),
        AgentError::Config(_)
    ));
}

/// A Gemini run is one prompt per process: it takes no live input and refuses every operation.
#[test]
fn a_gemini_run_takes_no_live_input() {
    let provider = provider_with(UnenforcedRules::default());
    assert!(!provider.capabilities().live_input);
    let (_, control) = provider.start(spec(None)).unwrap().into_parts();
    assert!(matches!(
        control.send_message(&aidp_agents::UserMessage::default()),
        Err(AgentError::UnsupportedControl)
    ));
    assert!(matches!(
        control.interrupt(),
        Err(AgentError::UnsupportedControl)
    ));
    assert!(matches!(
        control.close_input(),
        Err(AgentError::UnsupportedControl)
    ));
}
