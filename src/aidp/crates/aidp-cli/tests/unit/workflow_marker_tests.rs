use super::*;
use aidp_testkit::env_guard::EnvGuard;
use aidp_util::env::VAULT_ENV;

#[test]
fn a_marker_that_cannot_be_written_is_reported() {
    let _vault = EnvGuard::set(VAULT_ENV, "off");
    let workspace = aidp_testkit::temp_workspace::bound_tempdir();
    let marker = run_in_flight_path(workspace.path());
    std::fs::create_dir_all(&marker).unwrap();
    let ctx = Ctx::for_test(workspace.path().to_path_buf(), None);
    assert!(mark_run_in_flight(&ctx, workspace.path(), "run-1", workspace.path()).is_err());
}
