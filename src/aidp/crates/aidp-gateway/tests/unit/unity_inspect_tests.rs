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

const PREFAB: &str = "%YAML 1.1
--- !u!1 &10
GameObject:
  m_Component:
  - component: {fileID: 11}
  m_Name: Hero
  m_IsActive: 1
--- !u!4 &11
Transform:
  m_GameObject: {fileID: 10}
  m_LocalPosition: {x: 0, y: 0, z: 0}
  m_LocalScale: {x: 1, y: 1, z: 1}
  m_Children: []
  m_Father: {fileID: 0}
";

fn unity_project() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let put = |rel: &str, text: &str| {
        let path = dir.path().join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    put("Assets/Hero.prefab", PREFAB);
    put(
        "Assets/Hero.prefab.meta",
        "guid: aaaa0000000000000000000000000001
",
    );
    dir
}

fn names(root: &Path) -> Vec<String> {
    let index = cached_index(root, false).unwrap();
    list_prefabs(root, &index)
        .into_iter()
        .map(|p| p.root_name)
        .collect()
}

#[test]
fn index_is_cached_until_invalidated_or_refreshed() {
    let dir = unity_project();
    let root = dir.path();
    let first = cached_index(root, false).unwrap();
    std::fs::write(root.join("Assets/Other.prefab"), PREFAB).unwrap();
    std::fs::write(
        root.join("Assets/Other.prefab.meta"),
        "guid: aaaa0000000000000000000000000002
",
    )
    .unwrap();
    assert!(Arc::ptr_eq(&first, &cached_index(root, false).unwrap()));
    assert_eq!(first.assets.len(), 1);
    assert_eq!(cached_index(root, true).unwrap().assets.len(), 2);
    std::fs::remove_file(root.join("Assets/Other.prefab")).unwrap();
    assert_eq!(cached_index(root, false).unwrap().assets.len(), 2);
    invalidate_index(root);
    assert_eq!(cached_index(root, false).unwrap().assets.len(), 1);
}

#[test]
fn patch_route_dry_run_keeps_cache_and_apply_invalidates_it() {
    let dir = unity_project();
    let root = dir.path();
    assert_eq!(names(root), ["Hero"]);
    let mut body = json!({
        "path": "Assets/Hero.prefab",
        "patches": [{ "file_id": "10", "property_path": "m_Name", "value": "Zed" }],
        "dry_run": true,
    });
    let RunFilesReply::Json(status, value) = patch_reply(root, &body) else {
        panic!()
    };
    assert_eq!((status, value["applied"].as_u64()), (200, Some(1)));
    assert!(value["diff"].as_str().unwrap().contains("+  m_Name: Zed"));
    assert!(std::fs::read_to_string(root.join("Assets/Hero.prefab"))
        .unwrap()
        .contains("m_Name: Hero"));
    assert_eq!(names(root), ["Hero"]);
    body["dry_run"] = json!(false);
    patch_reply(root, &body);
    assert_eq!(names(root), ["Zed"]);
    let RunFilesReply::Json(status, _) = patch_reply(
        root,
        &json!({ "path": "Assets/../x.prefab", "patches": [] }),
    ) else {
        panic!()
    };
    assert_eq!(status, 400);
    let RunFilesReply::Json(status, _) = patch_reply(root, &json!({ "nope": 1 })) else {
        panic!()
    };
    assert_eq!(status, 400);
}

#[test]
fn only_inspection_routes_match() {
    assert!(is_inspect_route(&["unity", "prefabs"]));
    assert!(is_inspect_route(&["unity", "prefab", "patch"]));
    assert!(is_inspect_route(&["unity", "anim"]));
    assert!(!is_inspect_route(&["unity", "status"]));
    assert!(!is_inspect_route(&["unity", "anim", "patch"]));
}
