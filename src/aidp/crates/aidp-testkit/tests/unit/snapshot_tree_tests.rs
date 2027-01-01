use super::*;

#[test]
fn test_snapshot_tree_basic() {
    let ws = crate::temp_workspace::TempWorkspace::new("snapshot_tree_basic");
    let base = ws.path();

    // Create test files
    fs::create_dir_all(base.join("a")).expect("create subdir a");
    fs::write(base.join("a/b.txt"), b"content of a/b.txt").expect("write a/b.txt");
    fs::write(base.join("c.txt"), b"content of c.txt").expect("write c.txt");

    // First snapshot
    let snap1 = snapshot_tree(base);
    assert_eq!(snap1.len(), 2);
    assert_eq!(snap1.get("a/b.txt"), Some(&b"content of a/b.txt".to_vec()));
    assert_eq!(snap1.get("c.txt"), Some(&b"content of c.txt".to_vec()));

    // Second snapshot of same content is identical
    let snap2 = snapshot_tree(base);
    assert_eq!(snap1, snap2);

    // Modify one file
    fs::write(base.join("a/b.txt"), b"modified content").expect("modify a/b.txt");
    let snap3 = snapshot_tree(base);

    // Third snapshot differs on exactly one key
    assert_eq!(snap3.len(), 2);
    assert_ne!(snap1, snap3);
    assert_eq!(snap3.get("c.txt"), snap1.get("c.txt"));
    assert_ne!(snap3.get("a/b.txt"), snap1.get("a/b.txt"));
}

#[test]
fn test_snapshot_tree_uses_forward_slashes() {
    let ws = crate::temp_workspace::TempWorkspace::new("snapshot_tree_slashes");
    let base = ws.path();

    // Create nested structure
    fs::create_dir_all(base.join("x").join("y").join("z")).expect("create nested dirs");
    fs::write(base.join("x/y/z/deep.txt"), b"deep").expect("write deep file");

    let snap = snapshot_tree(base);

    // Keys must use '/' separators, never '\'
    assert!(snap.contains_key("x/y/z/deep.txt"));
    assert!(!snap.iter().any(|(k, _)| k.contains('\\')));
}
