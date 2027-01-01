use super::*;
use aidp_testkit::temp_workspace::TempWorkspace;

const CONFIG_NAME: &str = "config.json";
const VAULT_ROOT: &str = "vault-root";
const BOM_CONFIG: &str = "\u{feff}{ \"providers\": { \"claude\": {} } }";
const TRAILING_COMMA_CONFIG: &str = "{ \"providers\": {}, }";

#[test]
fn a_config_saved_with_a_bom_keeps_its_other_keys() {
    let workspace = TempWorkspace::new("vault-config-bom");
    let file = workspace.child(CONFIG_NAME);
    std::fs::write(&file, BOM_CONFIG).unwrap();
    write_vault_key(&file, Path::new(VAULT_ROOT)).unwrap();
    let written: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(
        written,
        serde_json::json!({ "providers": { "claude": {} }, "vault": VAULT_ROOT })
    );
}

#[test]
fn a_config_with_a_syntax_error_is_refused_and_left_alone() {
    let workspace = TempWorkspace::new("vault-config-broken");
    let file = workspace.child(CONFIG_NAME);
    std::fs::write(&file, TRAILING_COMMA_CONFIG).unwrap();
    assert!(write_vault_key(&file, Path::new(VAULT_ROOT)).is_err());
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        TRAILING_COMMA_CONFIG
    );
}

#[test]
fn a_run_database_that_cannot_be_read_is_reported_with_the_vault_status() {
    let vault = aidp_testkit::temp_workspace::bound_tempdir();
    let (database, _) = aidp_state::vault_binding::resolve_for_vault(vault.path()).unwrap();
    database
        .write(|connection| Ok(connection.execute_batch("DROP TABLE runs")?))
        .unwrap();
    let (status, read) = collect_vault_status(vault.path(), Some(vault.path()));
    assert!(status.configured);
    assert!(read.is_err());
}
