use std::collections::BTreeMap;
use std::sync::Arc;

use aidp_agents::{
    models::{
        agent_spec::AgentSpec,
        enums::{agent_error::AgentError, permission_mode::PermissionMode},
    },
    AgentProvider, ProviderEntry, UnenforcedRules,
};
use aidp_core::process_runner::ScriptedProcessRunner;
use aidp_provider_stdio::models::constants::child_process::STREAM_JSON;
use aidp_testkit::{env_guard::EnvGuard, temp_workspace::TempWorkspace};
use aidp_util::env::HERMES_TRANSPORT_ENV;

use crate::models::constants::hermes_acp::TRANSPORT_ACP;
use crate::models::HermesProvider;
use aidp_util::env::HERMES_BIN_ENV;

const PROVIDER_ID: &str = "hermes";
const SOURCE_KEY: &str = "HERMES_TEST_SOURCE";
const SOURCE_VALUE: &str = "from-the-daemon";

fn provider_of(entry: &ProviderEntry) -> HermesProvider {
    let mut provider = HermesProvider::new(
        Arc::new(ScriptedProcessRunner::new()),
        PROVIDER_ID,
        PROVIDER_ID,
        entry,
    );
    provider.cli.probe = |_, _, _| None;
    provider
}

fn provider() -> HermesProvider {
    provider_of(&ProviderEntry::default())
}

fn entry_with(args: &[&str]) -> ProviderEntry {
    ProviderEntry {
        args: args.iter().map(|arg| (*arg).to_string()).collect(),
        ..ProviderEntry::default()
    }
}

fn with_binary(tag: &str) -> (TempWorkspace, EnvGuard) {
    let workspace = TempWorkspace::new(tag);
    let binary = workspace.child("hermes-stub");
    std::fs::write(&binary, "").unwrap();
    let guard = EnvGuard::with(&[
        (HERMES_BIN_ENV, Some(binary.to_str().unwrap())),
        (HERMES_TRANSPORT_ENV, Some(STREAM_JSON)),
    ]);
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
    let (workspace, _guard) = with_binary("hermes_provider_executable");
    assert_eq!(
        provider().executable().unwrap(),
        workspace.child("hermes-stub")
    );
}

/// Port of THEIRS `mcp_definitions_and_deny_rules_are_refused` at the provider boundary: `start`
/// and `validate_spec` both refuse, and a refused launch spawns nothing.
#[test]
fn start_and_validate_spec_refuse_what_the_cli_cannot_honour() {
    let (_workspace, _guard) = with_binary("hermes_provider_refuse");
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
    let (_workspace, _guard) = with_binary("hermes_provider_opt_in");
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
    let (_workspace, _guard) = with_binary("hermes_provider_env_from");
    let _source = EnvGuard::unset(SOURCE_KEY);
    let provider = provider_of(&ProviderEntry {
        env_from: BTreeMap::from([("HERMES_API_TOKEN".to_string(), SOURCE_KEY.to_string())]),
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
    let workspace = TempWorkspace::new("hermes_provider_missing");
    let empty = workspace.child("empty");
    std::fs::create_dir_all(&empty).unwrap();
    let _guard = EnvGuard::with(&[
        (HERMES_BIN_ENV, None),
        ("PATH", Some(empty.to_str().unwrap())),
    ]);
    let error = provider()
        .start(AgentSpec::default())
        .err()
        .expect("no cli");
    assert!(error.to_string().contains(HERMES_BIN_ENV), "{error}");
}

/// Subscription detection follows `--provider`: Anthropic shares the host plan, other plans are isolated.
#[test]
fn hermes_subscription_flags_match_configured_provider() {
    let anthropic = provider_of(&entry_with(&["--provider", "anthropic"]));
    assert!(anthropic.on_subscription());
    assert!(!anthropic.own_subscription());

    let antigravity = provider_of(&entry_with(&["--provider=antigravity"]));
    assert!(antigravity.on_subscription());
    assert!(antigravity.own_subscription());

    let custom = provider_of(&entry_with(&["--provider", "custom"]));
    assert!(!custom.on_subscription());
    assert!(!custom.own_subscription());
}

#[test]
fn the_quota_source_of_an_entry_is_its_provider_flag() {
    let flagged = provider_of(&entry_with(&["--provider", "custom"]));
    assert_eq!(flagged.quota_source_key(), Some("custom".to_string()));
    assert_eq!(provider().quota_source_key(), None);
}

/// A quota error is recognised by the generic markers (hermes has its own markers); an ordinary failure is not.
#[test]
fn hermes_quota_failures_are_recognised() {
    let provider = provider();
    assert!(!provider.on_subscription());
    for text in [
        "[API Error: 429 RESOURCE_EXHAUSTED]",
        "You exceeded your current quota",
        "Provider rate limit hit",
    ] {
        assert!(provider.is_quota_failure(text), "{text}");
    }
    assert!(!provider.is_quota_failure("tool call failed: no such file"));
}

/// `provider` on a program that exists, whatever the machine has installed.
fn pinned(mut provider: HermesProvider) -> HermesProvider {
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

/// Each mapped model takes every reasoning level; a chosen pair reaches `-m` and `--reasoning`.
#[test]
fn interactive_command_opens_on_the_chosen_model_and_reasoning() {
    let workspace = TempWorkspace::new("hermes_provider_interactive");
    let home = workspace.path().to_str().unwrap();
    let _env = EnvGuard::with(&[
        ("LOCALAPPDATA", Some(home)),
        ("USERPROFILE", Some(home)),
        ("HOME", Some(home)),
    ]);
    let entry = ProviderEntry {
        models: BTreeMap::from([("medium".to_string(), "auto".to_string())]),
        ..ProviderEntry::default()
    };
    let provider = pinned(provider_of(&entry));
    let catalog = provider.models();
    assert_eq!(catalog.len(), 1);
    assert!(catalog[0].accepts("ultra"));
    let mut request = interactive(None, false);
    request.model = Some("auto".to_string());
    request.effort = Some("minimal".to_string());
    let command = provider.interactive_command(&request).unwrap();
    assert_eq!(
        command.args,
        ["-m", "auto", "--reasoning", "minimal", "--x"]
    );
}

/// Before `hermes acp` has listed its models, one only it knows keeps the effort asked for.
#[test]
fn an_unlisted_model_keeps_its_effort_while_the_catalog_is_unread() {
    let workspace = TempWorkspace::new("hermes_provider_unlisted");
    let home = workspace.path().to_str().unwrap();
    let _env = EnvGuard::with(&[
        ("LOCALAPPDATA", Some(home)),
        ("USERPROFILE", Some(home)),
        ("HOME", Some(home)),
    ]);
    let mut request = interactive(None, false);
    request.model = Some("vendor:unlisted".to_string());
    request.effort = Some("high".to_string());
    let command = pinned(provider()).interactive_command(&request).unwrap();
    assert_eq!(
        command.args,
        ["-m", "vendor:unlisted", "--reasoning", "high", "--x"]
    );
}

fn default_model_args(entry: &ProviderEntry, model: Option<&str>) -> Vec<String> {
    let mut request = interactive(None, false);
    request.model = model.map(str::to_string);
    pinned(provider_of(entry))
        .interactive_command(&request)
        .unwrap()
        .args
}

/// No model: the first catalog model, else the medium tier model, else no `-m`; an explicit model wins.
#[test]
fn a_launch_with_no_model_uses_the_entry_default() {
    let mapped = ProviderEntry {
        models: BTreeMap::from([("medium".to_string(), "mid".to_string())]),
        ..ProviderEntry::default()
    };
    assert_eq!(default_model_args(&mapped, None), ["-m", "mid", "--x"]);
    assert_eq!(default_model_args(&mapped, Some("")), ["-m", "mid", "--x"]);
    assert_eq!(
        default_model_args(&mapped, Some("own")),
        ["-m", "own", "--x"]
    );
    let cataloged = ProviderEntry {
        catalog: vec![aidp_api_types::ModelChoice::new("first", &["low"])],
        ..mapped
    };
    assert_eq!(default_model_args(&cataloged, None), ["-m", "first", "--x"]);
    assert_eq!(default_model_args(&ProviderEntry::default(), None), ["--x"]);
}

/// A resumed session passes `--resume <id>`; a new one passes nothing of its own.
#[test]
fn interactive_command_resumes_with_the_conversation_flag() {
    let provider = pinned(provider());
    let resumed = provider
        .interactive_command(&interactive(Some("abc-1"), true))
        .unwrap();
    assert_eq!(resumed.args, ["--resume", "abc-1", "--x"]);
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

#[test]
fn only_the_acp_transport_takes_images() {
    for (transport, images) in [(STREAM_JSON, false), (TRANSPORT_ACP, true)] {
        let _guard = EnvGuard::set(HERMES_TRANSPORT_ENV, transport);
        assert_eq!(provider().capabilities().images, images);
    }
}

#[test]
fn interactive_command_refuses_a_cli_that_cannot_be_found() {
    let _guard = EnvGuard::set(HERMES_BIN_ENV, "not/absolute");
    let error = provider()
        .interactive_command(&interactive(None, false))
        .expect_err("no cli");
    assert!(error.to_string().contains(HERMES_BIN_ENV), "{error}");
}
