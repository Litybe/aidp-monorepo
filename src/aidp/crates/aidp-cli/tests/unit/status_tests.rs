use super::*;
use aidp_testkit::env_guard::EnvGuard;
use aidp_util::env::VAULT_ENV;

#[test]
fn a_run_database_that_cannot_be_read_is_an_error_not_an_empty_list() {
    let _vault = EnvGuard::set(VAULT_ENV, "off");
    let workspace = aidp_testkit::temp_workspace::bound_tempdir();
    let (database, _) = aidp_state::vault_binding::resolve_for_vault(workspace.path()).unwrap();
    database
        .write(|connection| Ok(connection.execute_batch("DROP TABLE runs")?))
        .unwrap();
    assert!(collect_runs(workspace.path()).is_err());
}
