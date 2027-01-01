use super::*;
use aidp_testkit::temp_workspace::TempWorkspace;

const GATEWAY_DIR_VARIABLE: &str = "AIDP_GATEWAY_DIR";

#[test]
fn a_different_state_directory_warns_and_names_the_variable() {
    let root = TempWorkspace::new("paths-mismatch");
    let served = root.child("served");
    let resolved = root.child("default");
    let warning = state_dir_mismatch_warning(&served, Some(&resolved)).expect("a warning");
    assert!(warning.contains(GATEWAY_DIR_VARIABLE));
    assert!(warning.contains(&served.display().to_string()));
    assert!(warning.contains(&resolved.display().to_string()));
}

#[test]
fn the_same_directory_or_no_resolution_stays_silent() {
    let root = TempWorkspace::new("paths-match");
    let dir = root.child("gateway");
    std::fs::create_dir_all(&dir).unwrap();
    let alias = dir.join("..").join("gateway");
    assert_eq!(state_dir_mismatch_warning(&dir, Some(&alias)), None);
    assert_eq!(state_dir_mismatch_warning(&dir, None), None);
}
