use super::*;

#[test]
fn the_editor_version_is_the_first_named_one() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(editor_version(dir.path()), None);
    std::fs::create_dir_all(dir.path().join("ProjectSettings")).unwrap();
    for (text, version) in [
        (
            "m_EditorVersion: 6000.0.23f1\r\nm_EditorVersionWithRevision: x (y)\r\n",
            Some("6000.0.23f1"),
        ),
        ("m_EditorVersion:\nother", None),
        ("m_EditorVersionWithRevision: 1\n", None),
    ] {
        std::fs::write(dir.path().join(UNITY_PROJECT_MARKER), text).unwrap();
        assert_eq!(editor_version(dir.path()).as_deref(), version, "{text:?}");
    }
}
