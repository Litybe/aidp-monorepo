use super::*;
use aidp_testkit::write_file::write_file;

#[test]
fn hidden_and_nested_folders_are_skipped_and_a_blank_name_is_the_folder() {
    let root = tempfile::tempdir().unwrap();
    write_file(root.path(), "kept/SKILL.md", "---\nname: \"  \"\n---\n");
    write_file(root.path(), "kept/inner/SKILL.md", "x");
    write_file(root.path(), ".trash/SKILL.md", "x");
    write_file(root.path(), "group/deep/SKILL.md", "x");

    let found = manifests(root.path(), 1);

    assert_eq!(found, vec![root.path().join("kept").join(SKILL_MANIFEST)]);
    assert_eq!(describe(&found[0]), Some(("kept".to_string(), None)));
}
