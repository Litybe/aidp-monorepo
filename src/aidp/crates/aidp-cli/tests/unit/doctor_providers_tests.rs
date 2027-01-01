use super::{providers_check_from, DoctorCheckName};
use aidp_agents::{models::enums::agent_error::AgentError, ProviderEntry, ProvidersConfig};

const CUSTOM_PROVIDER: &str = "custom";
const CUSTOM_PROGRAM: &str = "custom-bin";

fn config_with(id: &str, program: &str) -> ProvidersConfig {
    let mut config = ProvidersConfig::default();
    config.entries.insert(
        id.to_string(),
        ProviderEntry {
            program: Some(program.to_string()),
            ..ProviderEntry::default()
        },
    );
    config
}

#[test]
fn missing_binary_fails_and_names_provider_and_program() {
    let config = config_with(CUSTOM_PROVIDER, CUSTOM_PROGRAM);
    let lookup = |_id: &str, program: &str| (program == "claude").then(|| "1.0".to_string());
    let check = providers_check_from(Ok(config), &lookup);
    assert!(!check.ok);
    assert_eq!(check.name, DoctorCheckName::Providers);
    assert!(check.detail.contains(CUSTOM_PROVIDER));
    assert!(check.detail.contains(CUSTOM_PROGRAM));
    assert!(check.fix.is_some());
}

#[test]
fn all_binaries_present_is_ok() {
    let config = config_with(CUSTOM_PROVIDER, CUSTOM_PROGRAM);
    let lookup = |_: &str, _: &str| Some("2.0".to_string());
    let check = providers_check_from(Ok(config), &lookup);
    assert!(check.ok);
    assert!(check
        .detail
        .contains(&format!("{CUSTOM_PROVIDER} ({CUSTOM_PROGRAM}) 2.0")));
}

#[test]
fn fake_provider_is_not_probed() {
    let config = config_with("fake", "nothing");
    let lookup = |_id: &str, program: &str| (program == "claude").then(|| "1.0".to_string());
    assert!(providers_check_from(Ok(config), &lookup).ok);
}

#[test]
fn invalid_config_fails_with_the_error_message() {
    let error = AgentError::Config("boom".into());
    let message = error.to_string();
    let check = providers_check_from(Err(error), &|_, _| None);
    assert!(!check.ok);
    assert_eq!(check.detail, message);
}

/// An alias is probed under its own id with the program of its runner, one row per entry.
#[test]
fn every_entry_is_probed_under_its_id() {
    let mut config = config_with(CUSTOM_PROVIDER, CUSTOM_PROGRAM);
    config.entries.insert(
        "free".to_string(),
        ProviderEntry {
            runner: Some(aidp_agents::ProviderRunner::Claude),
            ..ProviderEntry::default()
        },
    );
    let seen = std::cell::RefCell::new(Vec::new());
    let lookup = |id: &str, program: &str| {
        seen.borrow_mut()
            .push((id.to_string(), program.to_string()));
        Some("1.0".to_string())
    };
    assert!(providers_check_from(Ok(config), &lookup).ok);
    assert_eq!(
        *seen.borrow(),
        vec![
            ("claude".to_string(), "claude".to_string()),
            (CUSTOM_PROVIDER.to_string(), CUSTOM_PROGRAM.to_string()),
            ("free".to_string(), "claude".to_string()),
        ]
    );
}

/// The executable probed is the one a launch runs: `AIDP_CLAUDE_BIN` for a claude entry, a `PATH` lookup otherwise.
#[test]
fn executable_is_resolved_like_the_launch() {
    let directory = tempfile::tempdir().unwrap();
    let launcher = directory.path().join("claude-launcher");
    std::fs::write(&launcher, "x").unwrap();
    let mut config = config_with(CUSTOM_PROVIDER, CUSTOM_PROGRAM);
    config.entries.insert(
        "free".to_string(),
        ProviderEntry {
            runner: Some(aidp_agents::ProviderRunner::Claude),
            ..ProviderEntry::default()
        },
    );
    let _env = aidp_testkit::env_guard::EnvGuard::with(&[
        ("AIDP_CLAUDE_BIN", Some(launcher.to_str().unwrap())),
        ("PATH", Some("")),
    ]);
    for id in ["claude", "free"] {
        let found =
            aidp_gateway_sessions::builtin_providers::provider_executable(&config, id, "claude");
        assert_eq!(found.as_deref(), Some(launcher.as_path()), "{id}");
    }
    assert_eq!(
        aidp_gateway_sessions::builtin_providers::provider_executable(
            &config,
            CUSTOM_PROVIDER,
            CUSTOM_PROGRAM
        ),
        None
    );
}

/// New (the gemini side of THEIRS `4b9e53d`): a gemini entry is probed through the file a launch
/// runs, `AIDP_GEMINI_BIN` winning, a `gemini.cmd` shim included; `AIDP_CLAUDE_BIN` does not leak into it.
#[test]
fn a_gemini_entry_is_probed_through_its_own_executable() {
    let directory = tempfile::tempdir().unwrap();
    let shim = directory.path().join("gemini.cmd");
    let launcher = directory.path().join("claude-launcher");
    std::fs::write(&shim, "x").unwrap();
    std::fs::write(&launcher, "x").unwrap();
    let mut config = config_with(CUSTOM_PROVIDER, CUSTOM_PROGRAM);
    config.entries.insert(
        "gem".to_string(),
        ProviderEntry {
            runner: Some(aidp_agents::ProviderRunner::Gemini),
            ..ProviderEntry::default()
        },
    );
    let _env = aidp_testkit::env_guard::EnvGuard::with(&[
        ("AIDP_GEMINI_BIN", Some(shim.to_str().unwrap())),
        ("AIDP_CLAUDE_BIN", Some(launcher.to_str().unwrap())),
        ("PATH", Some("")),
    ]);
    let found =
        aidp_gateway_sessions::builtin_providers::provider_executable(&config, "gem", "gemini");
    assert_eq!(found.as_deref(), Some(shim.as_path()));
    let claude =
        aidp_gateway_sessions::builtin_providers::provider_executable(&config, "claude", "claude");
    assert_eq!(claude.as_deref(), Some(launcher.as_path()));
}
