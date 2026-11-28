use crate::config::{CLAUDE_PROVIDER, FAKE_PROVIDER};
use crate::models::enums::agent_error::AgentError;
use crate::models::providers_config::ProvidersConfig;

const FIXTURE: &str = include_str!("../fixtures/providers_config.json");
const EMPTY_FIXTURE: &str = include_str!("../fixtures/providers_config_empty.json");
const UNKNOWN_DEFAULT_FIXTURE: &str =
    include_str!("../fixtures/providers_config_unknown_default.json");
const WITH_FAKE_FIXTURE: &str = include_str!("../fixtures/providers_config_with_fake.json");
const CLAUDE_ALIAS_FIXTURE: &str = include_str!("../fixtures/providers_config_claude_alias.json");
const GEMINI_FIXTURE: &str = include_str!("../fixtures/providers_config_gemini.json");
const GEMINI_PROVIDER: &str = "gemini";
const GEMINI_CUSTOM_PROVIDER: &str = "pro-router";
const GEMINI_CUSTOM_PROGRAM: &str = "gemini-nightly";
const GEMINI_ENV_KEY: &str = "GOOGLE_GENAI_USE_GCA";
const GEMINI_ENV_VALUE: &str = "true";
const ALIAS_PROVIDER: &str = "free";
const ALIAS_ENV_KEY: &str = "ANTHROPIC_BASE_URL";
const ALIAS_ENV_VALUE: &str = "http://127.0.0.1:4000";
const OTHER_PROVIDER: &str = "other";
const OTHER_PROGRAM: &str = "other-cli";
const ZETA_PROVIDER: &str = "zeta";
const UNKNOWN_PROVIDER: &str = "ghost";

/// Parses a fixture into a validated config.
fn config_from(fixture: &str) -> ProvidersConfig {
    let json: serde_json::Value = serde_json::from_str(fixture).unwrap();
    ProvidersConfig::from_config_json(&json).unwrap()
}

/// The providers key of the fixture is read with its models and args.
#[test]
fn parses_fixture_providers_key() {
    let config = config_from(FIXTURE);
    assert_eq!(config.default_id(), CLAUDE_PROVIDER);
    assert_eq!(config.entries["claude"].models["opus"], "claude-opus-5-5");
    assert_eq!(config.entries[OTHER_PROVIDER].args, vec!["--json"]);
}

/// An absent providers key yields the default config.
#[test]
fn absent_key_gives_default_config() {
    let config = config_from(EMPTY_FIXTURE);
    assert_eq!(config.default_id(), CLAUDE_PROVIDER);
    assert!(config.entries.is_empty());
}

/// A default naming an unknown provider is refused.
#[test]
fn unknown_default_is_refused() {
    let json: serde_json::Value = serde_json::from_str(UNKNOWN_DEFAULT_FIXTURE).unwrap();
    let error = ProvidersConfig::from_config_json(&json).unwrap_err();
    assert!(matches!(error, AgentError::UnknownProvider { .. }));
    assert!(error.to_string().contains(UNKNOWN_PROVIDER));
}

/// A missing config file yields the default config.
#[test]
fn missing_file_gives_default_config() {
    let dir = std::env::temp_dir().join("aidp-agents-no-config");
    let config = ProvidersConfig::load(&dir).unwrap();
    assert_eq!(config, ProvidersConfig::default());
}

/// The program is the configured one, else the id, and none for fake.
#[test]
fn program_for_uses_entry_then_id_and_skips_fake() {
    let config = config_from(FIXTURE);
    assert_eq!(
        config.program_for(OTHER_PROVIDER).as_deref(),
        Some(OTHER_PROGRAM)
    );
    assert_eq!(
        config.program_for(UNKNOWN_PROVIDER).as_deref(),
        Some(UNKNOWN_PROVIDER)
    );
    assert_eq!(config.program_for(FAKE_PROVIDER), None);
}

/// Claude comes first, then configured entries, never fake.
#[test]
fn providers_to_probe_lists_claude_first_without_fake() {
    let expected = vec![
        (CLAUDE_PROVIDER.to_string(), CLAUDE_PROVIDER.to_string()),
        (OTHER_PROVIDER.to_string(), OTHER_PROGRAM.to_string()),
        (ZETA_PROVIDER.to_string(), ZETA_PROVIDER.to_string()),
    ];
    assert_eq!(
        config_from(WITH_FAKE_FIXTURE).providers_to_probe(),
        expected
    );
}

/// An empty config probes claude alone.
#[test]
fn providers_to_probe_defaults_to_claude() {
    let expected = vec![(CLAUDE_PROVIDER.to_string(), CLAUDE_PROVIDER.to_string())];
    assert_eq!(config_from(EMPTY_FIXTURE).providers_to_probe(), expected);
}

/// Only `claude` and the entries declaring the claude runner run on Claude Code.
#[test]
fn claude_runner_marks_an_alias() {
    let config = config_from(CLAUDE_ALIAS_FIXTURE);
    assert!(config.runs_on_claude(CLAUDE_PROVIDER));
    assert!(config.runs_on_claude(ALIAS_PROVIDER));
    assert!(!config.runs_on_claude(OTHER_PROVIDER));
    assert!(!config.runs_on_claude(UNKNOWN_PROVIDER));
}

/// An alias carries its environment and is probed as `claude`; other ids have no environment.
#[test]
fn alias_has_its_environment_and_the_claude_program() {
    let config = config_from(CLAUDE_ALIAS_FIXTURE);
    assert_eq!(
        config
            .env_for(ALIAS_PROVIDER)
            .get(ALIAS_ENV_KEY)
            .map(String::as_str),
        Some(ALIAS_ENV_VALUE)
    );
    assert!(config.env_for(CLAUDE_PROVIDER).is_empty());
    assert_eq!(
        config.program_for(ALIAS_PROVIDER).as_deref(),
        Some(CLAUDE_PROVIDER)
    );
}

/// Only the entries declaring the gemini runner run on the Gemini CLI.
#[test]
fn gemini_runner_marks_its_entries_only() {
    let config = config_from(GEMINI_FIXTURE);
    assert!(config.runs_on_gemini(GEMINI_PROVIDER));
    assert!(config.runs_on_gemini(GEMINI_CUSTOM_PROVIDER));
    assert!(!config.runs_on_gemini(OTHER_PROVIDER));
    assert!(!config.runs_on_gemini(CLAUDE_PROVIDER));
    assert!(!config.runs_on_claude(GEMINI_PROVIDER));
}

/// A gemini entry runs `gemini` unless it names a program, carries its environment and is probed.
#[test]
fn gemini_entry_has_its_program_environment_and_probe() {
    let config = config_from(GEMINI_FIXTURE);
    assert_eq!(
        config.program_for(GEMINI_PROVIDER).as_deref(),
        Some(GEMINI_PROVIDER)
    );
    assert_eq!(
        config.program_for(GEMINI_CUSTOM_PROVIDER).as_deref(),
        Some(GEMINI_CUSTOM_PROGRAM)
    );
    assert_eq!(
        config
            .env_for(GEMINI_PROVIDER)
            .get(GEMINI_ENV_KEY)
            .map(String::as_str),
        Some(GEMINI_ENV_VALUE)
    );
    assert!(config
        .providers_to_probe()
        .contains(&(GEMINI_PROVIDER.to_string(), GEMINI_PROVIDER.to_string())));
}

/// The runner of an id is the one its entry declares, `claude` being fixed to the Claude runner.
#[test]
fn runner_of_reads_the_entry_and_fixes_the_builtin_id() {
    use crate::models::enums::provider_runner::ProviderRunner;
    let config = config_from(GEMINI_FIXTURE);
    assert_eq!(
        config.runner_of(CLAUDE_PROVIDER),
        Some(ProviderRunner::Claude)
    );
    assert_eq!(
        config.runner_of(GEMINI_PROVIDER),
        Some(ProviderRunner::Gemini)
    );
    assert_eq!(config.runner_of(OTHER_PROVIDER), None);
    assert_eq!(config.runner_of(UNKNOWN_PROVIDER), None);
    assert_eq!(ProviderRunner::Claude.default_program(), CLAUDE_PROVIDER);
    assert_eq!(ProviderRunner::Gemini.default_program(), GEMINI_PROVIDER);
}

/// Only the Claude runner rides the subscription, and an endpoint of its own takes the alias off it.
#[test]
fn only_a_claude_runner_without_an_endpoint_rides_the_subscription() {
    let alias = config_from(CLAUDE_ALIAS_FIXTURE);
    assert!(alias.on_subscription(CLAUDE_PROVIDER));
    assert!(!alias.on_subscription(ALIAS_PROVIDER));
    let gemini = config_from(GEMINI_FIXTURE);
    assert!(!gemini.on_subscription(GEMINI_PROVIDER));
    assert!(gemini.entries[GEMINI_PROVIDER]
        .env
        .contains_key(GEMINI_ENV_KEY));
    assert!(!gemini.entries[GEMINI_PROVIDER].overrides_endpoint());
    assert!(alias.entries[ALIAS_PROVIDER].overrides_endpoint());
}
