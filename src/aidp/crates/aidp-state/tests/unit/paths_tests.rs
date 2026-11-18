use super::*;

#[test]
fn db_path_is_state_db_under_the_state_dir() {
    let dir = Path::new("some").join("dir");
    assert_eq!(db_path(&dir), dir.join("state.db"));
}

#[test]
fn only_a_cargo_run_binary_in_deps_is_a_test_binary() {
    let test_exe = Path::new("repo")
        .join("target")
        .join("debug")
        .join("deps")
        .join("aidp-1a2b");
    assert!(is_cargo_test_binary(&test_exe, true));
    assert!(!is_cargo_test_binary(&test_exe, false));
    let installed = Path::new("opt").join("aidp").join("deps").join("aidp");
    assert!(!is_cargo_test_binary(&installed, false));
    let elsewhere = Path::new("repo").join("target").join("debug").join("aidp");
    assert!(!is_cargo_test_binary(&elsewhere, true));
}

#[test]
fn a_guarded_process_accepts_a_gateway_dir_only_when_acknowledged() {
    assert!(default_state_forbidden());
    assert!(!gateway_dir_allowed(r"D:\AIDP\gateway", None));
    assert!(!gateway_dir_allowed(r"D:\AIDP\gateway", Some(r"D:\other")));
    assert!(gateway_dir_allowed(
        r"D:\AIDP\gateway",
        Some(r"D:\AIDP\gateway")
    ));
}
