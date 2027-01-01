use super::*;

#[test]
fn every_part_is_one_component_and_no_part_keeps_the_root() {
    let root = Path::new("project");
    assert_eq!(
        join_parts(root, &[".aidp", "editor", "heartbeat.json"]),
        root.join(".aidp").join("editor").join("heartbeat.json")
    );
    assert_eq!(join_parts(root, &[]), root);
}
