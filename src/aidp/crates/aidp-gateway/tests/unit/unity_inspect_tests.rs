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
    let RunFilesReply::Json(status, value) = patch_reply(root, &body, patch_prefab) else {
        panic!()
    };
    assert_eq!((status, value["applied"].as_u64()), (200, Some(1)));
    assert!(value["diff"].as_str().unwrap().contains("+  m_Name: Zed"));
    assert!(std::fs::read_to_string(root.join("Assets/Hero.prefab"))
        .unwrap()
        .contains("m_Name: Hero"));
    assert_eq!(names(root), ["Hero"]);
    body["dry_run"] = json!(false);
    patch_reply(root, &body, patch_prefab);
    assert_eq!(names(root), ["Zed"]);
    let RunFilesReply::Json(status, _) = patch_reply(
        root,
        &json!({ "path": "Assets/../x.prefab", "patches": [] }),
        patch_prefab,
    ) else {
        panic!()
    };
    assert_eq!(status, 400);
    let RunFilesReply::Json(status, _) = patch_reply(root, &json!({ "nope": 1 }), patch_prefab)
    else {
        panic!()
    };
    assert_eq!(status, 400);
}

#[test]
fn only_inspection_routes_match() {
    assert!(InspectRoute::parse(&["unity", "prefabs"]).is_some());
    assert!(InspectRoute::parse(&["unity", "prefab", "patch"]).is_some());
    assert!(InspectRoute::parse(&["unity", "anim"]).is_some());
    for route in [
        &["unity", "animators"][..],
        &["unity", "animator"],
        &["unity", "scriptables"],
        &["unity", "scriptables", "table"],
        &["unity", "scriptable", "patch"],
        &["unity", "scenes"],
    ] {
        assert!(InspectRoute::parse(route).is_some(), "{route:?}");
    }
    assert!(InspectRoute::parse(&["unity", "scenes", "patch"]).is_none());
    assert!(InspectRoute::parse(&["unity", "scriptable"]).is_none());
    assert!(InspectRoute::parse(&["unity", "status"]).is_none());
    assert!(InspectRoute::parse(&["unity", "anim", "patch"]).is_none());
}

#[test]
fn scriptable_patch_route_confines_to_assets_and_invalidates_cache() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("Assets")).unwrap();
    std::fs::write(
        root.join("Assets/Q.asset"),
        "%YAML 1.1\n--- !u!114 &11400000\nMonoBehaviour:\n  m_Script: {fileID: 11500000, guid: aaaa0000000000000000000000000002, type: 3}\n  m_Name: Q\n  reward: 5\n",
    )
    .unwrap();
    std::fs::write(
        root.join("Assets/Q.asset.meta"),
        "guid: aaaa0000000000000000000000000001\n",
    )
    .unwrap();
    let mut body = json!({
        "path": "Assets/Q.asset",
        "patches": [{ "file_id": "11400000", "property_path": "reward", "value": "9" }],
        "dry_run": true,
    });
    let RunFilesReply::Json(status, value) = patch_reply(root, &body, patch_scriptable) else {
        panic!()
    };
    assert_eq!((status, value["applied"].as_u64()), (200, Some(1)));
    assert!(std::fs::read_to_string(root.join("Assets/Q.asset"))
        .unwrap()
        .contains("reward: 5"));
    body["dry_run"] = json!(false);
    patch_reply(root, &body, patch_scriptable);
    assert!(std::fs::read_to_string(root.join("Assets/Q.asset"))
        .unwrap()
        .contains("reward: 9"));
    body["path"] = json!("Assets/Q.prefab");
    let RunFilesReply::Json(status, _) = patch_reply(root, &body, patch_scriptable) else {
        panic!()
    };
    assert_eq!(status, 400);
}

#[test]
fn palette_build_and_profiler_routes_match_by_method() {
    assert!(InspectRoute::parse(&["unity", "palette"]).is_some());
    assert!(InspectRoute::parse(&["unity", "build"]).is_some());
    assert!(InspectRoute::parse(&["unity", "profiler", "snapshot"]).is_some());
    assert!(InspectRoute::parse(&["unity", "profiler"]).is_none());
}

#[test]
fn palette_options_parse_the_query() {
    let query: HashMap<String, String> = [
        ("palette", "#111111,#fff"),
        ("palette_file", "Assets/a.gpl"),
        ("tolerance", "3"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect();
    let options = palette_options(&query).unwrap();
    assert_eq!(options.custom_palette.unwrap(), ["#111111", "#ffffff"]);
    assert_eq!(options.palette_file.as_deref(), Some("Assets/a.gpl"));
    assert_eq!(options.tolerance, 3);
    let bad: HashMap<String, String> = [("tolerance".to_string(), "x".to_string())].into();
    assert!(palette_options(&bad).is_err());
}

#[test]
fn snapshot_route_records_and_validates() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("unity-profiler/px.json");
    let body = json!({ "label": "a", "frame_time_ms": 16.6, "gc_alloc_kb": 2.0, "fps": 60.0 });
    let RunFilesReply::Json(status, reply) = snapshot_reply(&file, &body) else {
        panic!()
    };
    assert_eq!(status, 201);
    assert_eq!(reply["label"], "a");
    assert_eq!(load_profiler_snapshots(&file).unwrap().len(), 1);
    for bad in [
        json!({ "frame_time_ms": -1.0, "gc_alloc_kb": 1.0 }),
        json!({ "frame_time_ms": 1.0, "gc_alloc_kb": -0.5 }),
        json!({ "frame_time_ms": 1.0 }),
    ] {
        let RunFilesReply::Json(status, _) = snapshot_reply(&file, &bad) else {
            panic!()
        };
        assert_eq!(status, 400);
    }
    assert_eq!(load_profiler_snapshots(&file).unwrap().len(), 1);
}

#[test]
fn a_refused_patch_body_carries_error_and_code() {
    let dir = unity_project();
    let RunFilesReply::Json(status, value) =
        patch_reply(dir.path(), &json!({ "nope": 1 }), patch_prefab)
    else {
        panic!()
    };
    assert_eq!((status, value["code"].as_str()), (400, Some("bad_request")));
    assert!(value["error"].is_string());
}

#[test]
fn a_route_is_parsed_once_with_its_method() {
    let route = InspectRoute::parse(&["unity", "scriptables", "table"]);
    assert_eq!(route, Some(InspectRoute::ScriptableTable));
    assert!(!InspectRoute::ScriptableTable.is_post());
    let patch = InspectRoute::parse(&["unity", "prefab", "patch"]);
    assert_eq!(patch, Some(InspectRoute::PatchPrefab));
    assert!(InspectRoute::PatchPrefab.is_post());
    assert_eq!(InspectRoute::parse(&["unity", "file", "patch"]), None);
}

#[test]
fn a_unity_error_answers_the_status_of_its_kind() {
    let refused: Result<(), _> = Err(UnityError::CowRefused {
        reason: "dirty".into(),
    });
    let RunFilesReply::Json(status, body) = json_reply(refused) else {
        panic!("a JSON reply");
    };
    assert_eq!(status, 409);
    assert_eq!(body["code"], "conflict");
}
