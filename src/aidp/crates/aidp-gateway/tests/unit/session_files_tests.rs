use super::*;
use aidp_testkit::temp_workspace::TempWorkspace;
use std::fs;

fn touch(root: &Path, rel: &str) {
    let full = root.join(rel);
    fs::create_dir_all(full.parent().unwrap()).unwrap();
    fs::write(full, "").unwrap();
}

#[test]
fn lists_relative_files_skips_heavy_dirs_and_respects_limit_and_filter() {
    let ws = TempWorkspace::new("gw-session-files");
    touch(ws.path(), "Assets/Scripts/Player.cs");
    touch(ws.path(), "Assets/Scripts/Enemy.cs");
    touch(ws.path(), "README.md");
    touch(ws.path(), ".git/HEAD");
    touch(ws.path(), "Library/ShaderCache/a.bin");
    touch(ws.path(), "node_modules/pkg/index.js");

    let all = list_workspace_files(ws.path(), None, 50);
    assert!(!all.truncated);
    assert_eq!(
        all.files,
        vec![
            "Assets/Scripts/Enemy.cs",
            "Assets/Scripts/Player.cs",
            "README.md"
        ]
    );

    let filtered = list_workspace_files(ws.path(), Some("player"), 50);
    assert_eq!(filtered.files, vec!["Assets/Scripts/Player.cs"]);

    let bounded = list_workspace_files(ws.path(), None, 2);
    assert_eq!(bounded.files.len(), 2);
    assert!(bounded.truncated);
}
