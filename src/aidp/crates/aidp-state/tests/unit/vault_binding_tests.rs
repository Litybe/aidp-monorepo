use super::*;

#[test]
fn a_bound_vault_and_its_children_resolve_to_the_bound_database() {
    let vault = tempfile::tempdir().unwrap();
    let isolated = IsolatedState::bind(vault.path()).unwrap();
    let (first, root) = resolve_for_vault(vault.path()).unwrap();
    let (second, _) = resolve_for_vault(&vault.path().join("nested")).unwrap();
    assert!(Arc::ptr_eq(&first, &second));
    assert_eq!(root, normalize(vault.path()));
    assert!(first.file_path().unwrap().starts_with(isolated.state_dir()));
}

#[test]
fn two_vaults_stay_isolated() {
    let left = tempfile::tempdir().unwrap();
    let right = tempfile::tempdir().unwrap();
    let _left = IsolatedState::bind(left.path()).unwrap();
    let _right = IsolatedState::bind(right.path()).unwrap();
    let (a, _) = resolve_for_vault(left.path()).unwrap();
    let (b, _) = resolve_for_vault(right.path()).unwrap();
    assert!(!Arc::ptr_eq(&a, &b));
}

#[test]
fn dropping_the_guard_unbinds() {
    let vault = tempfile::tempdir().unwrap();
    let isolated = IsolatedState::bind(vault.path()).unwrap();
    assert!(bindings()
        .iter()
        .any(|(root, _)| *root == normalize(vault.path())));
    drop(isolated);
    assert!(!bindings()
        .iter()
        .any(|(root, _)| *root == normalize(vault.path())));
}
