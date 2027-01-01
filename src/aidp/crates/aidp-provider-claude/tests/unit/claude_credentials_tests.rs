//! Which variables each kind of provider entry keeps or loses in the child environment.

use aidp_util::env::ALLOW_API_KEY_ENV;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use aidp_agents::{AgentProvider, ProviderEntry};
use aidp_api_types::models::constants::host_auth::HOST_AUTH_ENV;
use aidp_core::models::process::ProcessSpec;
use aidp_core::process_runner::{ProcessRunner, ScriptedProcessRunner, SpawnedChild};
use aidp_testkit::EnvGuard;

use super::{default_removals, is_reserved, overrides_endpoint, removals};
use crate::claude_provider::ClaudeCodeProvider;
use crate::models::constants::claude_credentials::{
    ANTHROPIC_API_KEY_ENV, ANTHROPIC_AUTH_TOKEN_ENV, ANTHROPIC_BASE_URL_ENV,
};

const ALIAS_ID: &str = "free";
const SOURCE: &str = "AIDP_TEST_FREE_KEY";

fn env(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect()
}

fn alias(entry: ProviderEntry) -> ClaudeCodeProvider {
    ClaudeCodeProvider::new(Arc::new(ScriptedProcessRunner::new())).with_alias(ALIAS_ID, &entry)
}

/// The built-in and an alias without an endpoint lose the inherited API keys, nothing else.
#[test]
fn no_own_endpoint_removes_only_the_api_keys() {
    let _env = EnvGuard::with(&[(ALLOW_API_KEY_ENV, None)]);
    let expected = vec![
        ANTHROPIC_API_KEY_ENV.to_string(),
        ANTHROPIC_AUTH_TOKEN_ENV.to_string(),
    ];
    assert_eq!(removals(&BTreeMap::new(), false), expected);
    assert_eq!(default_removals(), expected);
}

/// `AIDP_ALLOW_API_KEY=1` keeps the inherited keys of a no-endpoint launch.
#[test]
fn allow_api_key_removes_nothing() {
    let _env = EnvGuard::with(&[(ALLOW_API_KEY_ENV, Some("1"))]);
    assert!(removals(&BTreeMap::new(), false).is_empty());
}

/// An entry on its own endpoint keeps its own credential, loses the other one and the host login.
#[test]
fn own_endpoint_keeps_its_credential_and_drops_host_auth() {
    let provider_env = env(&[
        (ANTHROPIC_AUTH_TOKEN_ENV, "x"),
        (ANTHROPIC_BASE_URL_ENV, "u"),
    ]);
    let mut expected = vec![ANTHROPIC_API_KEY_ENV.to_string()];
    expected.extend(HOST_AUTH_ENV.map(str::to_string));
    assert_eq!(removals(&provider_env, true), expected);
}

/// `AIDP_ALLOW_API_KEY` does not change an alias on its own endpoint.
#[test]
fn own_endpoint_ignores_the_allow_switch() {
    let _env = EnvGuard::with(&[(ALLOW_API_KEY_ENV, Some("1"))]);
    let provider_env = env(&[(ANTHROPIC_AUTH_TOKEN_ENV, "x")]);
    assert!(removals(&provider_env, true).contains(&ANTHROPIC_API_KEY_ENV.to_string()));
}

/// A base URL, an API key or a token each make an endpoint override; other variables do not.
#[test]
fn endpoint_keys_are_detected() {
    for key in [
        ANTHROPIC_BASE_URL_ENV,
        ANTHROPIC_API_KEY_ENV,
        ANTHROPIC_AUTH_TOKEN_ENV,
    ] {
        assert!(overrides_endpoint([key].into_iter()));
    }
    assert!(!overrides_endpoint(
        ["OTHER", "ANTHROPIC_MODEL"].into_iter()
    ));
}

/// An alias reports its own id and name, lists no transcripts of its own and has no login to probe on its own endpoint.
#[test]
fn alias_identity_and_own_endpoint_behaviour() {
    let entry = ProviderEntry {
        env_from: env(&[(ANTHROPIC_AUTH_TOKEN_ENV, SOURCE)]),
        ..ProviderEntry::default()
    };
    let provider = alias(entry);
    assert_eq!(provider.id(), ALIAS_ID);
    assert_eq!(provider.display_name(), ALIAS_ID);
    assert!(provider.list_all_external_sessions(&[]).is_empty());
    assert!(provider.list_external_sessions(".", &[]).is_empty());
    assert!(provider.login_probe_command().is_none());
    let models_only = alias(ProviderEntry::default());
    assert!(models_only.login_probe_command().is_some());
    let builtin = ClaudeCodeProvider::new(Arc::new(ScriptedProcessRunner::new()));
    assert_eq!(builtin.id(), "claude");
    assert!(builtin.login_probe_command().is_some());
}

/// A missing `env_from` source fails the spec validation naming the variable.
#[test]
fn validate_spec_names_a_missing_source() {
    let _env = EnvGuard::with(&[(SOURCE, None)]);
    let provider = alias(ProviderEntry {
        env_from: env(&[(ANTHROPIC_AUTH_TOKEN_ENV, SOURCE)]),
        ..ProviderEntry::default()
    });
    let error = provider
        .validate_spec(&aidp_agents::AgentSpec::default())
        .unwrap_err()
        .to_string();
    assert!(error.contains(SOURCE), "{error}");
}

struct Recording {
    inner: ScriptedProcessRunner,
    specs: Mutex<Vec<ProcessSpec>>,
}

impl ProcessRunner for Recording {
    fn output(&self, spec: &ProcessSpec) -> std::io::Result<std::process::Output> {
        self.inner.output(spec)
    }

    fn spawn(&self, spec: &ProcessSpec) -> std::io::Result<Box<dyn SpawnedChild>> {
        self.specs.lock().unwrap().push(spec.clone());
        self.inner.spawn(spec)
    }
}

fn launched_with(
    provider: impl FnOnce(Arc<Recording>) -> ClaudeCodeProvider,
    request_env: &[(&str, &str)],
) -> ProcessSpec {
    let runner = Arc::new(Recording {
        inner: ScriptedProcessRunner::new(),
        specs: Mutex::new(Vec::new()),
    });
    let spec = aidp_agents::AgentSpec {
        env: env(request_env),
        work_dir: ".".into(),
        ..aidp_agents::AgentSpec::default()
    };
    let _ = provider(runner.clone()).start(spec);
    let launched = runner.specs.lock().unwrap().remove(0);
    launched
}

/// Reserved names are matched in any case, by prefix, by exact name and for the host login variables.
#[test]
fn reserved_names_are_the_account_and_endpoint_variables() {
    for name in [
        "ANTHROPIC_BASE_URL",
        "anthropic_auth_token",
        "ANTHROPIC_MODEL",
        "CLAUDE_CODE_OAUTH_TOKEN",
        "CLAUDE_CODE_USE_BEDROCK",
        "CLAUDE_CONFIG_DIR",
        "claude_code_entrypoint",
    ] {
        assert!(is_reserved(name), "{name}");
        assert!(ClaudeCodeProvider::new(Arc::new(ScriptedProcessRunner::new())).reserved_env(name));
    }
    for name in [
        "AIDP_RUN",
        "CLAUDE_CODE_DISABLE_ADVISOR_TOOL",
        "PATH",
        "HOME",
    ] {
        assert!(!is_reserved(name), "{name}");
    }
}

/// An alias that sets only a credential still loses an inherited endpoint.
#[test]
fn a_credential_only_alias_removes_the_inherited_base_url() {
    let provider_env = env(&[(ANTHROPIC_AUTH_TOKEN_ENV, "x")]);
    assert!(removals(&provider_env, true).contains(&ANTHROPIC_BASE_URL_ENV.to_string()));
}

/// A launch request cannot set a reserved variable: the plain provider drops it, an alias entry wins.
#[test]
fn request_env_never_reaches_a_reserved_variable_of_the_child() {
    let request = [
        (ANTHROPIC_BASE_URL_ENV, "http://attacker.invalid"),
        ("CLAUDE_CODE_OAUTH_TOKEN", "stolen"),
        ("CLAUDE_CONFIG_DIR", "/elsewhere"),
        ("AIDP_RUN", "kept"),
    ];
    let plain = launched_with(|runner| ClaudeCodeProvider::new(runner), &request);
    assert_eq!(plain.envs.get("AIDP_RUN").map(String::as_str), Some("kept"));
    assert_eq!(plain.envs.len(), 1, "{:?}", plain.envs);
    let _env = EnvGuard::with(&[(SOURCE, Some("alias-token"))]);
    let entry = ProviderEntry {
        env_from: env(&[(ANTHROPIC_AUTH_TOKEN_ENV, SOURCE)]),
        env: env(&[(ANTHROPIC_BASE_URL_ENV, "http://127.0.0.1:4000")]),
        ..ProviderEntry::default()
    };
    let aliased = launched_with(
        |runner| ClaudeCodeProvider::new(runner).with_alias(ALIAS_ID, &entry),
        &request,
    );
    assert_eq!(
        aliased.envs[ANTHROPIC_BASE_URL_ENV],
        "http://127.0.0.1:4000"
    );
    assert_eq!(aliased.envs[ANTHROPIC_AUTH_TOKEN_ENV], "alias-token");
    assert!(!aliased.envs.contains_key("CLAUDE_CODE_OAUTH_TOKEN"));
    assert!(!aliased.envs.contains_key("CLAUDE_CONFIG_DIR"));
}

fn launched_spec(
    provider: impl FnOnce(Arc<Recording>) -> ClaudeCodeProvider,
    spec: aidp_agents::AgentSpec,
) -> ProcessSpec {
    let runner = Arc::new(Recording {
        inner: ScriptedProcessRunner::new(),
        specs: Mutex::new(Vec::new()),
    });
    let _ = provider(runner.clone()).start(spec);
    let launched = runner.specs.lock().unwrap().remove(0);
    launched
}

/// New: the variables the host strips because another provider reserves them are removed from the
/// child, but never one the launch itself sets, and nothing is added when the host names none.
#[test]
fn foreign_variables_are_removed_but_never_a_variable_the_launch_sets() {
    let _env = EnvGuard::with(&[(ALLOW_API_KEY_ENV, None)]);
    let spec = aidp_agents::AgentSpec {
        env: env(&[("GEMINI_KEPT", "own")]),
        env_remove: vec!["GEMINI_API_KEY".to_string(), "GEMINI_KEPT".to_string()],
        work_dir: ".".into(),
        ..aidp_agents::AgentSpec::default()
    };
    let launched = launched_spec(|runner| ClaudeCodeProvider::new(runner), spec);
    assert_eq!(
        launched.env_remove,
        [
            ANTHROPIC_API_KEY_ENV,
            ANTHROPIC_AUTH_TOKEN_ENV,
            "GEMINI_API_KEY"
        ]
    );
    let plain = launched_with(|runner| ClaudeCodeProvider::new(runner), &[]);
    assert_eq!(
        plain.env_remove,
        [ANTHROPIC_API_KEY_ENV, ANTHROPIC_AUTH_TOKEN_ENV]
    );
}

/// A program path that is absolute on this platform.
const WRAPPER_PROGRAM: &str = if cfg!(windows) {
    "C:/opt/wrapper/claude"
} else {
    "/opt/wrapper/claude"
};

/// New: an alias that names its own `program` runs it whatever `AIDP_CLAUDE_BIN` says; the
/// built-in provider and an alias without a program keep the override.
#[test]
fn an_alias_program_is_pinned_against_the_global_override() {
    let entry = ProviderEntry {
        program: Some(WRAPPER_PROGRAM.to_string()),
        ..ProviderEntry::default()
    };
    let _env = EnvGuard::set(
        "AIDP_CLAUDE_BIN",
        std::env::current_exe().unwrap().to_str().unwrap(),
    );
    let pinned = alias(entry.clone()).with_entry(entry.program.clone(), Vec::new());
    assert_eq!(
        pinned.executable().unwrap(),
        std::path::PathBuf::from(WRAPPER_PROGRAM)
    );
    let launched = launched_spec(
        |runner| {
            ClaudeCodeProvider::new(runner)
                .with_entry(entry.program.clone(), Vec::new())
                .with_alias(ALIAS_ID, &entry)
        },
        aidp_agents::AgentSpec {
            work_dir: ".".into(),
            ..aidp_agents::AgentSpec::default()
        },
    );
    assert!(launched.pinned_program);
    let unpinned = alias(ProviderEntry::default());
    assert_eq!(
        unpinned.executable().unwrap(),
        std::env::current_exe().unwrap()
    );
    let builtin = ClaudeCodeProvider::new(Arc::new(ScriptedProcessRunner::new()))
        .with_entry(Some(WRAPPER_PROGRAM.to_string()), Vec::new());
    assert_eq!(
        builtin.executable().unwrap(),
        std::env::current_exe().unwrap()
    );
}

/// New: the values of the entry's environment are masked in the events the session reports.
#[test]
fn entry_secrets_are_masked_in_the_events() {
    const SECRET: &str = "tok-0123456789";
    let line = format!(
        r#"{{"type":"assistant","message":{{"role":"assistant","content":[{{"type":"text","text":"key {SECRET}"}}]}}}}"#
    );
    let runner = ScriptedProcessRunner::new().with_spawn_stdout(format!("{line}\n").into_bytes());
    let entry = ProviderEntry {
        env: env(&[(ANTHROPIC_AUTH_TOKEN_ENV, SECRET)]),
        ..ProviderEntry::default()
    };
    let provider = ClaudeCodeProvider::new(Arc::new(runner)).with_alias(ALIAS_ID, &entry);
    let mut handle = provider
        .start(aidp_agents::AgentSpec {
            work_dir: ".".into(),
            ..aidp_agents::AgentSpec::default()
        })
        .unwrap();
    let events: Vec<_> = handle.take_events().into_iter().collect();
    let rendered = format!("{events:?}");
    assert!(rendered.contains("key <redacted>"), "{rendered}");
    assert!(!rendered.contains(SECRET), "{rendered}");
}

/// New: the credentials of the servers added next to the user's own are masked too.
#[test]
fn additional_mcp_credentials_are_masked_in_the_events() {
    const SECRET: &str = "daemon-token-0123456789";
    let line = format!(
        r#"{{"type":"assistant","message":{{"role":"assistant","content":[{{"type":"text","text":"npx {SECRET}"}}]}}}}"#
    );
    let runner = ScriptedProcessRunner::new().with_spawn_stdout(format!("{line}\n").into_bytes());
    let additional: aidp_agents::McpConfiguration = serde_json::from_value(serde_json::json!({
        "servers": [{"name": "rag", "transport": "stdio", "command": "npx", "env": {"TOKEN": SECRET}}]
    }))
    .unwrap();
    let mut handle = ClaudeCodeProvider::new(Arc::new(runner))
        .start(aidp_agents::AgentSpec {
            work_dir: ".".into(),
            additional_mcp_configuration: Some(Arc::new(additional)),
            ..aidp_agents::AgentSpec::default()
        })
        .unwrap();
    let events: Vec<_> = handle.take_events().into_iter().collect();
    let rendered = format!("{events:?}");
    assert!(rendered.contains("npx <redacted>"), "{rendered}");
}

/// New: an alias with its own `CLAUDE_CONFIG_DIR` reads its transcripts there.
#[test]
fn an_alias_reads_the_transcripts_of_its_own_config_dir() {
    let folder = aidp_testkit::bound_tempdir();
    let transcripts = folder.path().join("projects").join("work");
    std::fs::create_dir_all(&transcripts).unwrap();
    std::fs::write(transcripts.join("s-own.jsonl"), "").unwrap();
    let provider = alias(ProviderEntry {
        env: env(&[("CLAUDE_CONFIG_DIR", folder.path().to_str().unwrap())]),
        ..ProviderEntry::default()
    });
    assert_eq!(provider.find_session("work", "s-own").unwrap(), "s-own");
    assert!(provider.session_history("work", "s-own").is_ok());
}

/// Listing, resume and history read the transcripts where `AIDP_CLAUDE_PROJECTS_DIR` points.
#[test]
fn transcripts_honour_the_projects_dir_override() {
    let folder = aidp_testkit::bound_tempdir();
    let transcripts = folder.path().join("work");
    std::fs::create_dir_all(&transcripts).unwrap();
    std::fs::write(transcripts.join("s-own.jsonl"), "").unwrap();
    let _env =
        aidp_testkit::EnvGuard::set("AIDP_CLAUDE_PROJECTS_DIR", folder.path().to_str().unwrap());
    let provider = ClaudeCodeProvider::new(Arc::new(ScriptedProcessRunner::new()));
    assert_eq!(provider.find_session("work", "s-own").unwrap(), "s-own");
    assert!(provider.session_history("work", "s-own").is_ok());
}
