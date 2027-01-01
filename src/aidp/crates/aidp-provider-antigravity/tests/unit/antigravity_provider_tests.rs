use aidp_util::env::ANTIGRAVITY_BIN_ENV;
use std::collections::BTreeMap;
use std::sync::atomic::Ordering;
use std::sync::Arc;

use aidp_agents::{
    models::{
        agent_spec::AgentSpec,
        enums::{agent_error::AgentError, permission_mode::PermissionMode},
    },
    AgentProvider, ProviderEntry, UnenforcedRules,
};
use aidp_core::process_runner::ScriptedProcessRunner;
use aidp_testkit::{env_guard::EnvGuard, temp_workspace::TempWorkspace};

use crate::models::AntigravityProvider;

const PROVIDER_ID: &str = "antigravity";
const SOURCE_KEY: &str = "ANTIGRAVITY_TEST_SOURCE";
const SOURCE_VALUE: &str = "from-the-daemon";

fn provider_of(entry: &ProviderEntry) -> AntigravityProvider {
    let provider = AntigravityProvider::new(
        Arc::new(ScriptedProcessRunner::new()),
        PROVIDER_ID,
        PROVIDER_ID,
        entry,
    );
    provider.cli.listing.started.store(true, Ordering::SeqCst);
    provider
}

fn provider() -> AntigravityProvider {
    provider_of(&ProviderEntry::default())
}

fn with_binary(tag: &str) -> (TempWorkspace, EnvGuard) {
    let workspace = TempWorkspace::new(tag);
    let binary = workspace.child("antigravity-stub");
    std::fs::write(&binary, "").unwrap();
    let guard = EnvGuard::set(ANTIGRAVITY_BIN_ENV, binary.to_str().unwrap());
    (workspace, guard)
}

/// Port of THEIRS `capabilities_are_honest`: resume, nothing else.
#[test]
fn capabilities_are_honest() {
    let provider = provider();
    let capabilities = provider.capabilities();
    assert_eq!(provider.id(), PROVIDER_ID);
    assert!(capabilities.resume);
}

/// New: a session id that could pass as a flag is refused before it reaches `--resume`.
#[test]
fn an_unsafe_session_id_is_refused() {
    let provider = provider();
    assert!(provider.validate_session_id(SOURCE_VALUE).is_ok());
    for unsafe_id in ["--yolo", "", "a b", "../x"] {
        assert!(matches!(
            provider.validate_session_id(unsafe_id),
            Err(AgentError::Config(_))
        ));
    }
}

/// New: the doctor probes the resolved executable.
#[test]
fn the_executable_is_the_resolved_program() {
    let (workspace, _guard) = with_binary("antigravity_provider_executable");
    assert_eq!(
        provider().executable().unwrap(),
        workspace.child("antigravity-stub")
    );
}

/// Port of THEIRS `mcp_definitions_and_deny_rules_are_refused` at the provider boundary: `start`
/// and `validate_spec` both refuse, and a refused launch spawns nothing.
#[test]
fn start_and_validate_spec_refuse_what_the_cli_cannot_honour() {
    let (_workspace, _guard) = with_binary("antigravity_provider_refuse");
    let provider = provider();
    let launch = AgentSpec {
        denied_shell_commands: vec!["rm".to_string()],
        ..AgentSpec::default()
    };
    assert!(matches!(
        provider.validate_spec(&launch),
        Err(AgentError::InvalidReply(_))
    ));
    assert!(matches!(
        provider.start(launch).err().expect("refused"),
        AgentError::InvalidReply(_)
    ));
}

/// A budget cap is refused by default and runs on the opt-in; an autonomous launch always runs
/// and the provider reports the deny list it skips.
#[test]
fn the_opt_in_lets_an_unenforceable_restriction_through() {
    let (_workspace, _guard) = with_binary("antigravity_provider_opt_in");
    let capped = AgentSpec {
        max_budget_usd: Some(1.0),
        ..AgentSpec::default()
    };
    assert!(matches!(
        provider().start(capped.clone()).err().expect("refused"),
        AgentError::InvalidReply(_)
    ));
    let allowing = provider_of(&ProviderEntry {
        unenforced_rules: UnenforcedRules::Allow,
        ..ProviderEntry::default()
    });
    assert!(allowing.start(capped).is_ok());
    let autonomous = AgentSpec {
        autonomous: true,
        permission_mode: PermissionMode::Bypass,
        ..AgentSpec::default()
    };
    assert!(provider().start(autonomous.clone()).is_ok());
    assert_eq!(provider().unenforced_restrictions(&autonomous).len(), 1);
    assert!(provider()
        .unenforced_restrictions(&AgentSpec::default())
        .is_empty());
}

/// New: a missing `env_from` source refuses validation, naming the variable.
#[test]
fn a_missing_env_source_refuses_the_launch() {
    let (_workspace, _guard) = with_binary("antigravity_provider_env_from");
    let _source = EnvGuard::unset(SOURCE_KEY);
    let provider = provider_of(&ProviderEntry {
        env_from: BTreeMap::from([("ANTIGRAVITY_API_TOKEN".to_string(), SOURCE_KEY.to_string())]),
        ..ProviderEntry::default()
    });
    let error = provider
        .validate_spec(&AgentSpec::default())
        .unwrap_err()
        .to_string();
    assert!(error.contains(SOURCE_KEY), "{error}");
}

/// New: with no CLI to run, `start` fails there and then, not at the first prompt.
#[test]
fn a_missing_cli_fails_at_start() {
    let workspace = TempWorkspace::new("antigravity_provider_missing");
    let empty = workspace.child("empty");
    std::fs::create_dir_all(&empty).unwrap();
    let _guard = EnvGuard::with(&[
        (ANTIGRAVITY_BIN_ENV, None),
        ("PATH", Some(empty.to_str().unwrap())),
    ]);
    let error = provider()
        .start(AgentSpec::default())
        .err()
        .expect("no cli");
    assert!(error.to_string().contains(ANTIGRAVITY_BIN_ENV), "{error}");
}

/// A quota error is recognised by the generic markers (agy has none of its own); an ordinary failure is not.
#[test]
fn antigravity_quota_failures_are_recognised() {
    let provider = provider();
    assert!(provider.on_subscription());
    assert!(provider.own_subscription());
    for text in [
        "[API Error: 429 RESOURCE_EXHAUSTED]",
        "You exceeded your current quota",
    ] {
        assert!(provider.is_quota_failure(text), "{text}");
    }
    assert!(!provider.is_quota_failure("tool call failed: no such file"));
    assert!(!provider.is_quota_failure("explain the quota system"));
}

/// `provider` on a program that exists, whatever the machine has installed.
fn pinned(mut provider: AntigravityProvider) -> AntigravityProvider {
    let program = std::env::current_exe()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    provider.program.clone_from(&program);
    provider.entry.program = Some(program);
    provider
}

fn interactive(session_id: Option<&str>, resume: bool) -> aidp_agents::InteractiveRequest {
    aidp_agents::InteractiveRequest {
        cwd: "/work".to_string(),
        session_id: session_id.map(str::to_string),
        resume,
        extra_args: vec!["--x".to_string()],
        ..aidp_agents::InteractiveRequest::default()
    }
}

/// The slug a launch really runs is reported only when the provider joined it, so a session is priced by it.
#[test]
fn the_launched_model_is_the_joined_slug_only_when_it_was_joined() {
    let provider = provider();
    assert_eq!(
        provider
            .launched_model(Some("gemini-4-neon"), Some("high"))
            .as_deref(),
        Some("gemini-4-neon-high")
    );
    assert_eq!(
        provider.launched_model(Some("gemini-4-neon-high"), Some("low")),
        None
    );
    assert_eq!(provider.launched_model(Some("gemini-4-neon"), None), None);
}

/// A chosen model and effort open the session on their joined slug.
#[test]
fn interactive_command_opens_on_the_chosen_model_and_effort() {
    let mut request = interactive(None, false);
    request.model = Some("gemini-4-neon".to_string());
    request.effort = Some("low".to_string());
    let command = pinned(provider()).interactive_command(&request).unwrap();
    assert_eq!(command.args, ["--model", "gemini-4-neon-low", "--x"]);
}

/// A resumed conversation passes `--conversation <id>`; a new one passes nothing of its own.
#[test]
fn interactive_command_resumes_with_the_conversation_flag() {
    let provider = pinned(provider());
    let resumed = provider
        .interactive_command(&interactive(Some("abc-1"), true))
        .unwrap();
    assert_eq!(resumed.args, ["--conversation", "abc-1", "--x"]);
    let new = provider
        .interactive_command(&interactive(Some("abc-1"), false))
        .unwrap();
    assert_eq!(new.args, ["--x"]);
    assert_eq!(new.session_id, None);
    assert_eq!(resumed.session_id.as_deref(), Some("abc-1"));
    assert!(provider
        .interactive_command(&interactive(Some("a b;"), true))
        .is_err());
}

/// Tokens are priced with the entry's `prices`; a model it does not list has no cost at all.
#[test]
fn cost_is_tokens_times_the_entry_prices_and_unknown_without_one() {
    let entry: ProviderEntry =
        serde_json::from_str(r#"{"prices":{"pro":{"input":1.0,"output":4.0}}}"#).unwrap();
    let usage = aidp_agents::models::token_usage::TokenUsage {
        input: 1_000_000,
        output: 500_000,
        ..Default::default()
    };
    assert_eq!(
        provider_of(&entry).cost_usd(Some("pro"), &usage, None),
        Some(3.0)
    );
    assert_eq!(
        provider_of(&entry).cost_usd(Some("flash"), &usage, None),
        None
    );
}

#[test]
fn a_listing_that_could_not_start_is_tried_again() {
    let provider = provider_of(&ProviderEntry {
        program: Some("aidp-no-such-cli".to_string()),
        ..ProviderEntry::default()
    });
    provider.cli.listing.started.store(false, Ordering::SeqCst);

    provider.models();

    assert!(!provider.cli.listing.started.load(Ordering::SeqCst));
}
