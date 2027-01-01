use super::{providers_config, unknown_provider_errors};
use aidp_agents::ProvidersConfig;

const UNKNOWN_STAGE: &str = include_str!("../fixtures/pipeline_unknown_stage_provider.yaml");
const UNKNOWN_SETTINGS: &str = include_str!("../fixtures/pipeline_unknown_settings_provider.yaml");
const KNOWN: &str = include_str!("../fixtures/pipeline_known_provider.yaml");
const UNKNOWN_ID: &str = "nonexistent-provider";
const STAGE_NAME: &str = "build";
const SETTINGS_ROLE: &str = "settings.providers.executor";

/// Parses a fixture into a pipeline.
fn parse(yaml: &str) -> aidp_core::models::pipeline::Pipeline {
    serde_yaml::from_str(yaml).unwrap()
}

/// An unknown stage provider is rejected, naming provider and stage.
#[test]
fn unknown_stage_provider_names_provider_and_stage() {
    let error = unknown_provider_errors(&parse(UNKNOWN_STAGE), &ProvidersConfig::default())
        .unwrap_err()
        .to_string();
    assert!(
        error.contains(UNKNOWN_ID) && error.contains(STAGE_NAME),
        "{error}"
    );
}

/// An unknown settings provider is rejected, naming provider and role.
#[test]
fn unknown_settings_provider_names_provider_and_role() {
    let error = unknown_provider_errors(&parse(UNKNOWN_SETTINGS), &ProvidersConfig::default())
        .unwrap_err()
        .to_string();
    assert!(
        error.contains(UNKNOWN_ID) && error.contains(SETTINGS_ROLE),
        "{error}"
    );
}

/// Built-in providers pass.
#[test]
fn known_providers_pass() {
    assert!(unknown_provider_errors(&parse(KNOWN), &ProvidersConfig::default()).is_ok());
}

const AUTO: &str = include_str!("../fixtures/pipeline_auto_provider.yaml");

/// Port of `auto_provider_passes`: the reserved `auto` id passes in a stage and in settings.
#[test]
fn auto_provider_passes() {
    assert!(unknown_provider_errors(&parse(AUTO), &ProvidersConfig::default()).is_ok());
}

/// A config.json that cannot be parsed is reported, not replaced by the defaults.
#[test]
fn an_unreadable_providers_config_is_an_error_naming_the_file() {
    let home = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(home.path().join(".aidp")).unwrap();
    std::fs::write(home.path().join(".aidp").join("config.json"), "{").unwrap();

    let error = providers_config(Some(home.path())).unwrap_err().to_string();

    assert!(error.contains("config.json"), "{error}");
}
