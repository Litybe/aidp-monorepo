use super::*;

fn project() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("Assets/Art")).unwrap();
    std::fs::write(dir.path().join("Assets/Art/a.png"), b"png").unwrap();
    std::fs::write(dir.path().join("secret.png"), b"png").unwrap();
    dir
}

#[test]
fn resolves_a_media_file_under_assets() {
    let dir = project();
    let file = resolve_asset(dir.path(), "Assets/Art/a.png").unwrap();
    assert!(file.ends_with("a.png"));
    assert_eq!(mime_of(&file), Some("image/png"));
}

#[test]
fn rejects_traversal_and_paths_outside_assets() {
    let dir = project();
    for bad in [
        "Assets/../secret.png",
        "../secret.png",
        "secret.png",
        "Assets",
        "Assets/Art",
        "Assets/Art/a.png\0",
        r"Assets\Art\a.png",
        "/Assets/Art/a.png",
        "Assets/Art/missing.png",
        "AssetsX/Art/a.png",
    ] {
        assert!(resolve_asset(dir.path(), bad).is_none(), "{bad}");
    }
}

#[test]
fn only_media_types_have_a_mime() {
    assert_eq!(mime_of(Path::new("a.AIFF")), Some("audio/aiff"));
    assert_eq!(mime_of(Path::new("a.cs")), None);
}
