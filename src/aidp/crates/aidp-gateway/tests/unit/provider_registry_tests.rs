use super::*;
use aidp_core::process_runner::ScriptedProcessRunner;

const CONFIG: &str = include_str!("../fixtures/provider_registry/providers.json");
const CLAUDE: &str = "claude";
const ALIAS: &str = "free";
const GEMINI: &str = "gemini";
const BARE: &str = "bare";
const UNKNOWN: &str = "nowhere";

fn config() -> ProvidersConfig {
    serde_json::from_str(CONFIG).unwrap()
}

fn runner() -> Arc<dyn ProcessRunner> {
    Arc::new(ScriptedProcessRunner::new())
}

#[test]
fn the_builtin_id_is_the_entry_less_default_of_the_claude_runner() {
    let registry = RunnerRegistry::builtin();
    assert_eq!(registry.default_ids(), [CLAUDE]);
    assert_eq!(registry.default_id(), Some(CLAUDE));
    assert!(registry.is_builtin(CLAUDE));
    assert!(!registry.is_builtin(GEMINI));
    assert_eq!(registry.fixed_runner(CLAUDE), Some(ProviderRunner::Claude));
    assert_eq!(registry.fixed_runner(ALIAS), None);
    let provider = registry
        .build(CLAUDE, &ProvidersConfig::default(), &runner())
        .expect("the built-in id builds without an entry");
    assert_eq!(provider.id(), CLAUDE);
    assert!(provider.on_subscription());
    assert!(provider.legacy_session_key());
    assert!(provider.capabilities().live_input);
}

#[test]
fn an_alias_of_the_claude_runner_builds_a_claude_provider_under_its_own_id() {
    let registry = RunnerRegistry::builtin();
    let provider = registry
        .build(ALIAS, &config(), &runner())
        .expect("the alias declares a runner");
    assert_eq!(provider.id(), ALIAS);
    assert!(!provider.on_subscription());
    assert!(provider.legacy_session_key());
    assert!(provider.capabilities().live_input);
}

#[test]
fn a_gemini_entry_builds_a_gemini_provider_without_live_input() {
    let registry = RunnerRegistry::builtin();
    let provider = registry
        .build(GEMINI, &config(), &runner())
        .expect("the entry declares a runner");
    assert_eq!(provider.id(), GEMINI);
    assert!(!provider.on_subscription());
    assert!(!provider.legacy_session_key());
    let capabilities = provider.capabilities();
    assert!(!capabilities.live_input);
    assert!(capabilities.resume);
}

#[test]
fn an_entry_with_no_runner_and_an_unknown_id_build_nothing() {
    let registry = RunnerRegistry::builtin();
    assert!(registry.build(BARE, &config(), &runner()).is_none());
    assert!(registry.build(UNKNOWN, &config(), &runner()).is_none());
    assert_eq!(registry.runner_of(BARE, &config()), None);
}

#[test]
fn registering_a_runner_again_replaces_its_registration() {
    let replaced = ClaudeCodeProvider::registration();
    let registry = RunnerRegistry::builtin().register(RunnerRegistration {
        default_id: None,
        ..replaced
    });
    assert!(registry.default_ids().is_empty());
    assert!(registry
        .build(CLAUDE, &ProvidersConfig::default(), &runner())
        .is_none());
    assert_eq!(registry.command_builders().len(), 2);
}

#[test]
fn every_registered_program_has_a_command_builder() {
    let builders = RunnerRegistry::builtin().command_builders();
    let programs: Vec<&str> = builders.keys().map(String::as_str).collect();
    assert_eq!(programs, [CLAUDE, GEMINI]);
}
