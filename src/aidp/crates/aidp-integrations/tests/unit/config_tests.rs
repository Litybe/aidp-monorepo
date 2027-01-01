use super::*;
use crate::models::constants::squad::SQUAD_CONFIG_KEY;
use std::collections::BTreeMap;

const CONFIG_NAME: &str = "config.json";
const NAME_FIELD: &str = "name";
const CUSTOM_NAME: &str = "custom-squad";
const MALFORMED: &str = "not json";

/// A missing file yields the default config.
#[test]
fn missing_file_gives_the_default_config() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(
        load_config_from(&dir.path().join(CONFIG_NAME)).unwrap(),
        SquadConfig::default()
    );
}

/// A malformed file is an error naming it.
#[test]
fn malformed_file_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(CONFIG_NAME);
    std::fs::write(&path, MALFORMED).unwrap();
    let message = load_config_from(&path).unwrap_err().to_string();
    assert!(message.contains(CONFIG_NAME), "{message}");
}

/// The squad key overrides only the fields it names.
#[test]
fn squad_key_overrides_only_the_given_fields() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(CONFIG_NAME);
    let document = BTreeMap::from([(
        SQUAD_CONFIG_KEY,
        BTreeMap::from([(NAME_FIELD, CUSTOM_NAME)]),
    )]);
    std::fs::write(&path, serde_json::to_string(&document).unwrap()).unwrap();
    let cfg = load_config_from(&path).unwrap();
    assert_eq!(cfg.name, CUSTOM_NAME);
    assert_eq!(cfg.github_team, SquadConfig::default().github_team);
}

/// A null squad key means no squad config.
#[test]
fn null_squad_key_gives_the_default_config() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(CONFIG_NAME);
    let document = BTreeMap::from([(SQUAD_CONFIG_KEY, ())]);
    std::fs::write(&path, serde_json::to_string(&document).unwrap()).unwrap();
    assert_eq!(load_config_from(&path).unwrap(), SquadConfig::default());
}
