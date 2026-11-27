use std::path::PathBuf;

use aidp_agents::{AgentError, AgentProvider, AgentSpec};
use aidp_core::process_runner::ScriptedProcessRunner;
use std::sync::Arc;

use super::{gemini_args, gemini_prompt, resolve_gemini_program, GeminiProvider};
use crate::models::constants::gemini::GEMINI_BIN_ENV;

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
