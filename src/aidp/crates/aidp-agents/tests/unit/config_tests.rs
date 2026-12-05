use crate::config::{CLAUDE_PROVIDER, FAKE_PROVIDER};
use crate::models::enums::agent_error::AgentError;
use crate::models::enums::provider_runner::ProviderRunner;
use crate::models::providers_config::ProvidersConfig;

const FIXTURE: &str = include_str!("../fixtures/providers_config.json");
const EMPTY_FIXTURE: &str = include_str!("../fixtures/providers_config_empty.json");
const UNKNOWN_DEFAULT_FIXTURE: &str =
    include_str!("../fixtures/providers_config_unknown_default.json");
const WITH_FAKE_FIXTURE: &str = include_str!("../fixtures/providers_config_with_fake.json");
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

const ALIAS_FIXTURE: &str = include_str!("../fixtures/providers_config_claude_alias.json");
const ALIAS_PROVIDER: &str = "free";
const SOURCE_VARIABLE: &str = "FREE_LLM_KEY";
const TARGET_VARIABLE: &str = "ANTHROPIC_AUTH_TOKEN";
const SECRET: &str = "sk-secret-value";

fn config_error(providers: serde_json::Value) -> String {
    let json = serde_json::json!({ "providers": providers });
    ProvidersConfig::from_config_json(&json)
        .unwrap_err()
        .to_string()
}

/// An alias declares its runner, literal env, env_from and models; its program defaults to its runner's.
#[test]
fn alias_entry_parses_and_runs_the_runner_program() {
    let config = config_from(ALIAS_FIXTURE);
    let entry = &config.entries[ALIAS_PROVIDER];
    assert_eq!(entry.runner, Some(ProviderRunner::Claude));
    assert_eq!(entry.env_from[TARGET_VARIABLE], SOURCE_VARIABLE);
    assert_eq!(entry.models["sonnet"], "auto:coding");
    assert_eq!(
        config.runner_of(ALIAS_PROVIDER),
        Some(ProviderRunner::Claude)
    );
    assert_eq!(
        config.runner_of(CLAUDE_PROVIDER),
        Some(ProviderRunner::Claude)
    );
    assert_eq!(config.runner_of(FAKE_PROVIDER), None);
    assert_eq!(
        config.program_for(ALIAS_PROVIDER).as_deref(),
        Some(CLAUDE_PROVIDER)
    );
}

/// An unknown runner word is refused by the parser.
#[test]
fn unknown_runner_is_refused() {
    let error = config_error(serde_json::json!({ "free": { "runner": "nope" } }));
    assert!(error.contains("nope"), "{error}");
}

/// A built-in id takes no alias fields; the plain entry keeps its program, args and models.
#[test]
fn built_in_ids_are_refused_as_aliases() {
    for id in [CLAUDE_PROVIDER, FAKE_PROVIDER] {
        for entry in [
            serde_json::json!({ "runner": "claude" }),
            serde_json::json!({ "env": { "A": "b" } }),
            serde_json::json!({ "env_from": { "A": "B" } }),
        ] {
            let error = config_error(serde_json::json!({ id: entry }));
            assert!(error.contains(id) && error.contains("built-in"), "{error}");
        }
    }
    let plain = serde_json::json!({ "providers": { "claude": { "program": "claude", "models": { "opus": "x" } } } });
    assert!(ProvidersConfig::from_config_json(&plain).is_ok());
}

/// The same variable in `env` and `env_from`, and an empty name, are refused.
#[test]
fn ambiguous_or_empty_env_is_refused() {
    let both = config_error(serde_json::json!({
        "free": { "runner": "claude", "env": { "A": "1" }, "env_from": { "A": "B" } }
    }));
    assert!(both.contains("same variable"), "{both}");
    let empty = config_error(serde_json::json!({
        "free": { "runner": "claude", "env_from": { "A": "" } }
    }));
    assert!(empty.contains("empty variable name"), "{empty}");
}

/// `env_from` reads the daemon's variable; a missing or empty one fails naming it, never the value.
#[test]
fn env_from_resolves_and_names_a_missing_source() {
    let config = config_from(ALIAS_FIXTURE);
    let entry = &config.entries[ALIAS_PROVIDER];
    let lookup = |name: &str| (name == SOURCE_VARIABLE).then(|| SECRET.to_string());
    let resolved = entry.resolved_env(ALIAS_PROVIDER, lookup).unwrap();
    assert_eq!(resolved[TARGET_VARIABLE], SECRET);
    assert_eq!(resolved["ANTHROPIC_BASE_URL"], "http://127.0.0.1:4000");
    for missing in [None, Some(String::new())] {
        let error = entry
            .resolved_env(ALIAS_PROVIDER, |_| missing.clone())
            .unwrap_err()
            .to_string();
        assert!(
            error.contains(SOURCE_VARIABLE) && error.contains(ALIAS_PROVIDER),
            "{error}"
        );
    }
}

const GEMINI_FIXTURE: &str = include_str!("../fixtures/providers_config_gemini.json");
const ANTIGRAVITY_FIXTURE: &str = include_str!("../fixtures/providers_config_antigravity.json");
const HERMES_FIXTURE: &str = include_str!("../fixtures/providers_config_hermes.json");
const GEMINI_PROVIDER: &str = "gemini";
const GEMINI_CUSTOM_PROVIDER: &str = "pro-router";
const GEMINI_CUSTOM_PROGRAM: &str = "gemini-nightly";

/// Port of THEIRS `gemini_runner_marks_its_entries_only` and `gemini_entry_has_its_program_environment_and_probe`.
#[test]
fn gemini_entries_run_the_gemini_runner_with_their_program_and_env() {
    let config = config_from(GEMINI_FIXTURE);
    assert_eq!(
        config.runner_of(GEMINI_PROVIDER),
        Some(ProviderRunner::Gemini)
    );
    assert_eq!(
        config.runner_of(GEMINI_CUSTOM_PROVIDER),
        Some(ProviderRunner::Gemini)
    );
    assert_eq!(config.runner_of(OTHER_PROVIDER), None);
    assert_eq!(
        config.runner_of(CLAUDE_PROVIDER),
        Some(ProviderRunner::Claude)
    );
    assert_eq!(
        config.program_for(GEMINI_PROVIDER).as_deref(),
        Some(GEMINI_PROVIDER)
    );
    assert_eq!(
        config.program_for(GEMINI_CUSTOM_PROVIDER).as_deref(),
        Some(GEMINI_CUSTOM_PROGRAM)
    );
    assert_eq!(
        config.entries[GEMINI_PROVIDER].env["GOOGLE_GENAI_USE_GCA"],
        "true"
    );
    assert!(config
        .providers_to_probe()
        .contains(&(GEMINI_PROVIDER.to_string(), GEMINI_PROVIDER.to_string())));
}

/// New: an `antigravity` entry runs the `agy` program unless it names its own.
#[test]
fn antigravity_entries_run_the_agy_program() {
    let config = config_from(ANTIGRAVITY_FIXTURE);
    assert_eq!(
        config.runner_of("antigravity"),
        Some(ProviderRunner::Antigravity)
    );
    assert_eq!(config.program_for("antigravity").as_deref(), Some("agy"));
    assert_eq!(
        config.program_for("pinned").as_deref(),
        Some("/opt/agy/agy")
    );
}

/// New: a `hermes` entry runs the `hermes` program unless it names its own.
#[test]
fn hermes_entries_run_the_hermes_program() {
    let config = config_from(HERMES_FIXTURE);
    assert_eq!(config.runner_of("hermes"), Some(ProviderRunner::Hermes));
    assert_eq!(config.program_for("hermes").as_deref(), Some("hermes"));
    assert_eq!(
        config.program_for("pinned").as_deref(),
        Some("/opt/hermes/bin/hermes")
    );
}

/// New: `unenforced_rules` refuses by default, `allow` is read, and the default is not written back.
#[test]
fn unenforced_rules_default_to_refuse_and_round_trip() {
    use crate::models::enums::unenforced_rules::UnenforcedRules;
    let config = config_from(GEMINI_FIXTURE);
    assert_eq!(
        config.entries[GEMINI_PROVIDER].unenforced_rules,
        UnenforcedRules::Refuse
    );
    assert_eq!(
        config.entries[GEMINI_CUSTOM_PROVIDER].unenforced_rules,
        UnenforcedRules::Allow
    );
    let written = serde_json::to_value(&config.entries[GEMINI_PROVIDER]).unwrap();
    assert!(written.get("unenforced_rules").is_none());
    let written = serde_json::to_value(&config.entries[GEMINI_CUSTOM_PROVIDER]).unwrap();
    assert_eq!(written["unenforced_rules"], "allow");
}

#[test]
fn the_claude_max_utilization_of_an_earlier_release_is_read_and_never_written() {
    let json = serde_json::json!({
        "routing": { "default": ["claude"], "claude_max_utilization": 0.8 }
    });
    let config = ProvidersConfig::from_config_json(&json).unwrap();
    assert_eq!(config.routing.max_utilization, 0.8);
    let written = serde_json::to_value(&config.routing).unwrap();
    assert_eq!(written["max_utilization"], 0.8);
    assert!(written.get("claude_max_utilization").is_none());
}

/// `prices` is optional on an entry; when given it maps a model to USD per million tokens.
#[test]
fn prices_are_optional_and_parse_per_model() {
    let config = config_from(ALIAS_FIXTURE);
    assert!(config.entries[ALIAS_PROVIDER].prices.is_empty());
    let json = serde_json::json!({ "providers": { "gem": { "runner": "gemini", "prices": { "pro": { "input": 1.0, "output": 4.0, "cache_read": 0.25 } } } } });
    let priced = ProvidersConfig::from_config_json(&json).unwrap();
    let price = priced.entries["gem"].prices["pro"];
    assert_eq!(
        (
            price.input,
            price.output,
            price.cache_read,
            price.cache_write
        ),
        (1.0, 4.0, Some(0.25), None)
    );
}
