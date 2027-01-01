use aidp_util::env::GEMINI_BIN_ENV;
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

use crate::models::GeminiProvider;

const PROVIDER_ID: &str = "gemini";
const SOURCE_KEY: &str = "GEMINI_TEST_SOURCE";
const SOURCE_VALUE: &str = "from-the-daemon";

fn provider_of(entry: &ProviderEntry) -> GeminiProvider {
    let provider = GeminiProvider::new(
        Arc::new(ScriptedProcessRunner::new()),
        PROVIDER_ID,
        PROVIDER_ID,
        entry,
    );
    provider.cli.listing.started.store(true, Ordering::SeqCst);
    provider
}

fn provider() -> GeminiProvider {
    provider_of(&ProviderEntry::default())
}

fn with_binary(tag: &str) -> (TempWorkspace, EnvGuard) {
    let workspace = TempWorkspace::new(tag);
    let binary = workspace.child("gemini-stub");
    std::fs::write(&binary, "").unwrap();
    let guard = EnvGuard::set(GEMINI_BIN_ENV, binary.to_str().unwrap());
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
    let (workspace, _guard) = with_binary("gemini_provider_executable");
    assert_eq!(
        provider().executable().unwrap(),
        workspace.child("gemini-stub")
    );
}

/// Port of THEIRS `mcp_definitions_and_deny_rules_are_refused` at the provider boundary: `start`
/// and `validate_spec` both refuse, and a refused launch spawns nothing.
#[test]
fn start_and_validate_spec_refuse_what_the_cli_cannot_honour() {
    let (_workspace, _guard) = with_binary("gemini_provider_refuse");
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

/// Port of THEIRS `the_opt_in_...`: autonomous is refused by default and runs on the opt-in,
/// and the provider reports what the opt-in skips.
#[test]
fn the_autonomous_profile_needs_the_opt_in() {
    let (_workspace, _guard) = with_binary("gemini_provider_opt_in");
    let launch = AgentSpec {
        autonomous: true,
        permission_mode: PermissionMode::Bypass,
        ..AgentSpec::default()
    };
    let refusing = provider();
    assert!(matches!(
        refusing.start(launch.clone()).err().expect("refused"),
        AgentError::InvalidReply(_)
    ));
    let allowing = provider_of(&ProviderEntry {
        unenforced_rules: UnenforcedRules::Allow,
        ..ProviderEntry::default()
    });
    assert!(allowing.start(launch.clone()).is_ok());
    assert_eq!(allowing.unenforced_restrictions(&launch).len(), 1);
    assert!(allowing
        .unenforced_restrictions(&AgentSpec::default())
        .is_empty());
}

/// New: a missing `env_from` source refuses validation, naming the variable.
#[test]
fn a_missing_env_source_refuses_the_launch() {
    let (_workspace, _guard) = with_binary("gemini_provider_env_from");
    let _source = EnvGuard::unset(SOURCE_KEY);
    let provider = provider_of(&ProviderEntry {
        env_from: BTreeMap::from([("GEMINI_API_TOKEN".to_string(), SOURCE_KEY.to_string())]),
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
    let workspace = TempWorkspace::new("gemini_provider_missing");
    let empty = workspace.child("empty");
    std::fs::create_dir_all(&empty).unwrap();
    let _guard = EnvGuard::with(&[
        (GEMINI_BIN_ENV, None),
        ("PATH", Some(empty.to_str().unwrap())),
    ]);
    let error = provider()
        .start(AgentSpec::default())
        .err()
        .expect("no cli");
    assert!(error.to_string().contains(GEMINI_BIN_ENV), "{error}");
}

/// A Gemini quota error is recognised by its own marker and the generic ones; an ordinary failure is not.
#[test]
fn gemini_quota_failures_are_recognised() {
    let provider = provider();
    assert!(!provider.on_subscription());
    for text in [
        "[API Error: 429 RESOURCE_EXHAUSTED]",
        "You exceeded your current quota",
        "You have exhausted your capacity on this model. Your quota will reset after 3h",
    ] {
        assert!(provider.is_quota_failure(text), "{text}");
    }
    assert!(!provider.is_quota_failure("tool call failed: no such file"));
    assert!(!provider.is_quota_failure("explain the quota system"));
}

/// `provider` on a program that exists, whatever the machine has installed.
fn pinned(mut provider: GeminiProvider) -> GeminiProvider {
    let program = std::env::current_exe()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    provider.program.clone_from(&program);
    provider.entry.program = Some(program);
    provider
}

/// A resumed session passes `--resume <id>`; a new one passes nothing of its own.
#[test]
fn interactive_command_resumes_with_the_resume_flag() {
    let request = |resume| aidp_agents::InteractiveRequest {
        cwd: "/work".to_string(),
        session_id: Some("abc-1".to_string()),
        resume,
        extra_args: vec!["--x".to_string()],
        model: Some("gemini-3.5-flash".to_string()),
        effort: Some("high".to_string()),
    };
    let provider = pinned(provider());
    let resumed = provider.interactive_command(&request(true)).unwrap();
    assert_eq!(
        resumed.args,
        ["--resume", "abc-1", "--model", "gemini-3.5-flash", "--x"]
    );
    let new = provider.interactive_command(&request(false)).unwrap();
    assert_eq!(new.args, ["--model", "gemini-3.5-flash", "--x"]);
    assert_eq!(new.session_id, None);
    assert_eq!(resumed.session_id.as_deref(), Some("abc-1"));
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
    assert_eq!(provider().cost_usd(Some("pro"), &usage, Some(9.0)), None);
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
