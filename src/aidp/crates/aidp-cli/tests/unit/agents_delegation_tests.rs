use aidp_agents::{ProviderRunner, ProvidersConfig};

use super::{delegated_launch, output_tail, persona_body};
use crate::models::constants::agent_delegation::FAILURE_TAIL_CHARS;

const PROVIDERS: &str = include_str!("../fixtures/agent_delegation/providers.json");
const WORKER: &str = include_str!("../fixtures/agent_delegation/worker.md");
const ALIAS_PROVIDER: &str = "free";
const GEMINI_PROVIDER: &str = "gemini";
const GEMINI_ENV_KEY: &str = "GOOGLE_GENAI_USE_GCA";
const GEMINI_ENV_VALUE: &str = "true";
const GEMINI_MODEL: &str = "pro";
const UNIMPLEMENTED_PROVIDER: &str = "other";
const UNKNOWN_PROVIDER: &str = "ghost";
const TIER: &str = "sonnet";
const UNMAPPED_TIER: &str = "haiku";
const MAPPED_MODEL: &str = "auto:coding";
const PERMISSION_MODE: &str = "acceptEdits";
const ENV_KEY: &str = "ANTHROPIC_BASE_URL";
const ENV_VALUE: &str = "http://127.0.0.1:4000";
const PERSONA: &str = "You are the worker.\nStay in scope.\n";
const PLAIN_PERSONA: &str = "No front matter here.\n";
const EXPECTED_ARGUMENTS: [&str; 7] = [
    "-p",
    "--model",
    MAPPED_MODEL,
    "--permission-mode",
    PERMISSION_MODE,
    "--output-format",
    "text",
];
const PERSONA_FLAG: &str = "--append-system-prompt";

fn config() -> ProvidersConfig {
    let json: serde_json::Value = serde_json::from_str(PROVIDERS).unwrap();
    ProvidersConfig::from_config_json(&json).unwrap()
}

/// An alias of the claude runner yields its mapped model and its environment.
#[test]
fn alias_launch_carries_the_mapped_model_and_the_environment() {
    let launch = delegated_launch(&config(), ALIAS_PROVIDER, TIER, PERMISSION_MODE, None).unwrap();
    assert_eq!(launch.arguments, EXPECTED_ARGUMENTS);
    assert_eq!(
        launch.environment,
        vec![(ENV_KEY.to_string(), ENV_VALUE.to_string())]
    );
}

/// A tier the provider does not map is passed unchanged.
#[test]
fn unmapped_tier_is_passed_unchanged() {
    let launch = delegated_launch(
        &config(),
        ALIAS_PROVIDER,
        UNMAPPED_TIER,
        PERMISSION_MODE,
        None,
    )
    .unwrap();
    assert_eq!(launch.arguments[2], UNMAPPED_TIER);
}

/// The persona is appended as the system prompt.
#[test]
fn persona_is_appended_as_the_system_prompt() {
    let launch = delegated_launch(
        &config(),
        ALIAS_PROVIDER,
        TIER,
        PERMISSION_MODE,
        Some(PERSONA),
    )
    .unwrap();
    let tail = &launch.arguments[EXPECTED_ARGUMENTS.len()..];
    assert_eq!(tail, [PERSONA_FLAG, PERSONA]);
}

/// A provider that does not run on Claude Code is refused, and so is an unknown one.
#[test]
fn provider_without_the_claude_runner_is_refused() {
    for provider in [UNIMPLEMENTED_PROVIDER, UNKNOWN_PROVIDER] {
        let error = delegated_launch(&config(), provider, TIER, PERMISSION_MODE, None).unwrap_err();
        assert!(error.to_string().contains(provider));
    }
}

/// The front matter of an agent file is dropped; a file without one is kept whole.
#[test]
fn persona_body_drops_the_front_matter() {
    assert_eq!(persona_body(WORKER), PERSONA);
    assert_eq!(persona_body(PLAIN_PERSONA), PLAIN_PERSONA);
}

/// A gemini provider runs the gemini CLI: text output, mapped model, approval mode, its arguments.
#[test]
fn gemini_launch_carries_the_model_the_approval_mode_and_the_environment() {
    let launch = delegated_launch(&config(), GEMINI_PROVIDER, TIER, PERMISSION_MODE, None).unwrap();
    assert_eq!(launch.runner, ProviderRunner::Gemini);
    assert_eq!(launch.program, GEMINI_PROVIDER);
    assert_eq!(
        launch.arguments,
        [
            "--output-format",
            "text",
            "--model",
            GEMINI_MODEL,
            "--approval-mode",
            "auto_edit",
            "--debug"
        ]
    );
    assert_eq!(
        launch.environment,
        vec![(GEMINI_ENV_KEY.to_string(), GEMINI_ENV_VALUE.to_string())]
    );
    assert_eq!(launch.persona_prefix, None);
}

/// The permission mode of the task becomes the approval mode through the shared mapping.
#[test]
fn gemini_approval_mode_follows_the_permission_mode() {
    let expected = [
        ("bypassPermissions", "yolo"),
        ("plan", "plan"),
        ("default", "default"),
        ("dontAsk", "default"),
    ];
    for (mode, approval) in expected {
        let launch = delegated_launch(&config(), GEMINI_PROVIDER, TIER, mode, None).unwrap();
        assert_eq!(launch.arguments[5], approval, "{mode}");
    }
}

/// Gemini has no system-prompt flag: the persona travels in front of the task.
#[test]
fn gemini_persona_is_kept_for_the_task_text() {
    let launch = delegated_launch(
        &config(),
        GEMINI_PROVIDER,
        TIER,
        PERMISSION_MODE,
        Some(PERSONA),
    )
    .unwrap();
    assert_eq!(launch.persona_prefix.as_deref(), Some(PERSONA));
    assert!(!launch.arguments.iter().any(|argument| argument == PERSONA));
}

/// The claude path still names its own program and keeps the persona in the arguments.
#[test]
fn claude_launch_keeps_its_program_and_runner() {
    let launch = delegated_launch(&config(), ALIAS_PROVIDER, TIER, PERMISSION_MODE, None).unwrap();
    assert_eq!(launch.runner, ProviderRunner::Claude);
    assert_eq!(launch.program, "claude");
}

#[test]
fn output_tail_keeps_the_end_and_trims() {
    let long = format!(
        "{}END
",
        "x".repeat(FAILURE_TAIL_CHARS * 2)
    );
    let tail = output_tail(&long);
    assert_eq!(tail.chars().count(), FAILURE_TAIL_CHARS);
    assert!(tail.ends_with("END"));
    assert_eq!(
        output_tail(
            "  short error 
"
        ),
        "short error"
    );
    assert_eq!(output_tail(""), "");
}
