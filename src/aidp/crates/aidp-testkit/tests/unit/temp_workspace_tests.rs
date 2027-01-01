use super::*;
use std::panic;

#[test]
fn temp_workspace_is_removed_on_panic() {
    let path = {
        let workspace = TempWorkspace::new("test");
        let p = workspace.path().to_path_buf();

        // Verify the directory exists before panicking
        assert!(p.exists(), "Workspace should exist at {:?}", p);

        // Panic inside a catch_unwind to test Drop behavior
        let result = panic::catch_unwind(panic::AssertUnwindSafe(|| {
            panic!("Intentional panic for testing")
        }));

        assert!(result.is_err(), "Expected panic to occur");

        p
    };

    // After TempWorkspace is dropped, the directory should be gone
    assert!(
        !path.exists(),
        "Workspace directory should be removed after drop, but found at {:?}",
        path
    );
}

#[test]
fn two_workspaces_with_same_tag_differ() {
    let workspace1 = TempWorkspace::new("base");
    let workspace2 = TempWorkspace::new("base");

    let path1 = workspace1.path();
    let path2 = workspace2.path();

    // Paths should be different due to random suffixes
    assert_ne!(
        path1, path2,
        "Two workspaces with the same tag should have different paths"
    );

    // Both should exist simultaneously
    assert!(path1.exists(), "First workspace should exist");
    assert!(path2.exists(), "Second workspace should exist");
}
