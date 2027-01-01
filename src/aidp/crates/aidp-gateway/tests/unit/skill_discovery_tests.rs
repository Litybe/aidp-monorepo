use super::*;

fn write(root: &Path, relative: &str, content: &str) {
    let path = root.join(relative);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
}

#[test]
fn hidden_and_nested_folders_are_skipped_and_a_blank_name_is_the_folder() {
    let root = tempfile::tempdir().unwrap();
    write(root.path(), "kept/SKILL.md", "---\nname: \"  \"\n---\n");
    write(root.path(), "kept/inner/SKILL.md", "x");
    write(root.path(), ".trash/SKILL.md", "x");
    write(root.path(), "group/deep/SKILL.md", "x");

    let found = manifests(root.path(), 1);

    assert_eq!(found, vec![root.path().join("kept").join(SKILL_MANIFEST)]);
    assert_eq!(describe(&found[0]), Some(("kept".to_string(), None)));
}
