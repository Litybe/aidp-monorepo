use super::*;
use aidp_testkit::write_file::write_file;
use std::fs;
use std::path::Path;

const G_HERO: &str = "11111111111111111111111111111111";
const G_HERO_N: &str = "22222222222222222222222222222222";
const G_PREFAB: &str = "33333333333333333333333333333333";
const G_BIG: &str = "44444444444444444444444444444444";
const G_SFX: &str = "55555555555555555555555555555555";
const G_ORPHAN: &str = "66666666666666666666666666666666";
const G_PKG: &str = "77777777777777777777777777777777";
const G_GONE: &str = "88888888888888888888888888888888";
const G_SCENE: &str = "99999999999999999999999999999999";

fn meta(root: &Path, rel: &str, guid: &str, importer: &str) {
    write_file(
        root,
        format!("{rel}.meta"),
        format!("fileFormatVersion: 2\nguid: {guid}\n{importer}").as_bytes(),
    );
}

fn fixture() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write_file(r, "Assets/hero.png", b"png");
    meta(r, "Assets/hero.png", G_HERO, &format!(
        "TextureImporter:\n  secondarySpriteTextures:\n  - name: _NormalMap\n    texture: {{fileID: 2800000, guid: {G_HERO_N}, type: 3}}\n  spritePixelsToUnits: 16\n  textureSettings:\n    filterMode: 1\n  textureCompression: 1\n  textureType: 8\n"));
    write_file(r, "Assets/hero_n.png", b"png");
    meta(
        r,
        "Assets/hero_n.png",
        G_HERO_N,
        "TextureImporter:\n  textureType: 1\n",
    );
    write_file(r, "Assets/Prefabs/Hero.prefab", format!(
        "%YAML 1.1\n--- !u!114 &1\nMonoBehaviour:\n  m_Script: {{fileID: 0}}\n  sprite: {{fileID: 21300000, guid: {G_HERO}, type: 3}}\n  other: {{fileID: 1, guid: {G_GONE}, type: 3}}\n  builtin: {{fileID: 10, guid: 0000000000000000f000000000000000, type: 0}}\n  pkg: {{fileID: 1, guid: {G_PKG}, type: 3}}\n").as_bytes());
    meta(
        r,
        "Assets/Prefabs/Hero.prefab",
        G_PREFAB,
        "PrefabImporter:\n  userData:\n",
    );
    write_file(r, "Assets/Scenes/Main.unity", format!("%YAML 1.1\n--- !u!1 &1\n  prefab: {{fileID: 1, guid: {G_PREFAB}, type: 3}}\n  clip: {{fileID: 8300000, guid: {G_SFX}, type: 3}}\n").as_bytes());
    meta(r, "Assets/Scenes/Main.unity", G_SCENE, "DefaultImporter:\n");
    write_file(r, "Assets/Audio/music.wav", vec![0u8; 3 * 1024 * 1024]);
    meta(
        r,
        "Assets/Audio/music.wav",
        G_BIG,
        "AudioImporter:\n  defaultSettings:\n    loadType: 0\n  forceToMono: 0\n",
    );
    write_file(r, "Assets/Audio/step.ogg", b"ogg");
    meta(
        r,
        "Assets/Audio/step.ogg",
        G_SFX,
        "AudioImporter:\n  forceToMono: 0\n  defaultSettings:\n    loadType: 1\n",
    );
    write_file(r, "Assets/Unused/orphan.png", [0u8; 100]);
    meta(
        r,
        "Assets/Unused/orphan.png",
        G_ORPHAN,
        "TextureImporter:\n  textureType: 0\n",
    );
    write_file(r, "Assets/Resources/dyn.png", b"x");
    meta(
        r,
        "Assets/Resources/dyn.png",
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        "TextureImporter:\n",
    );
    write_file(
        r,
        "Packages/com.x/Thing.mat.meta",
        format!("guid: {G_PKG}\n").as_bytes(),
    );
    dir
}

#[test]
fn health_reports_every_kind() {
    let dir = fixture();
    let report = inspect_health(dir.path()).unwrap();
    let has = |kind, path: &str| {
        report
            .issues
            .iter()
            .any(|i| i.kind == kind && i.path == path)
    };
    assert!(has(IssueKind::MissingScript, "Assets/Prefabs/Hero.prefab"));
    assert!(has(IssueKind::BrokenGuid, "Assets/Prefabs/Hero.prefab"));
    assert_eq!(
        report
            .issues
            .iter()
            .filter(|i| i.kind == IssueKind::BrokenGuid)
            .count(),
        1
    );
    assert!(has(IssueKind::PixelArtImport, "Assets/hero.png"));
    assert!(has(IssueKind::AudioImport, "Assets/Audio/music.wav"));
    assert!(has(IssueKind::AudioImport, "Assets/Audio/step.ogg"));
    assert!(has(IssueKind::UnusedAsset, "Assets/Unused/orphan.png"));
    assert!(!has(IssueKind::UnusedAsset, "Assets/Resources/dyn.png"));
    assert!(!has(IssueKind::UnusedAsset, "Assets/hero_n.png"));
    assert_eq!(report.summary.unused_total, 2);
    assert_eq!(report.summary.errors, 2);
    assert_eq!(report.summary.warnings, 3);
}

#[test]
fn dependencies_both_directions() {
    let dir = fixture();
    let deps = inspect_dependencies(dir.path(), "Assets\\Prefabs\\Hero.prefab").unwrap();
    assert_eq!(deps.guid, G_PREFAB);
    assert_eq!(deps.references, ["Assets/hero.png"]);
    assert_eq!(deps.referenced_by, ["Assets/Scenes/Main.unity"]);
    assert!(inspect_dependencies(dir.path(), "Assets/nope.png").is_err());
}

#[test]
fn sprites_link_normal_maps() {
    let dir = fixture();
    let sprites = inspect_sprites(dir.path()).unwrap();
    let hero = sprites
        .iter()
        .find(|s| s.path == "Assets/hero.png")
        .unwrap();
    assert_eq!(hero.normal_map_path.as_deref(), Some("Assets/hero_n.png"));
    assert!(hero.normal_map_linked_in_meta);
    assert_eq!(hero.normal_map_type_ok, Some(true));
    assert_eq!(hero.ppu, Some(16.0));
    assert_eq!(hero.filter_mode, Some(1));
    assert_eq!(hero.referenced_by_count, 1);
    assert_eq!(sprites.len(), 3);
    assert!(sprites.iter().all(|s| s.path != "Assets/hero_n.png"));
}

#[test]
fn sprites_fall_back_to_naming_convention() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write_file(r, "Assets/a.png", b"p");
    meta(
        r,
        "Assets/a.png",
        G_HERO,
        "TextureImporter:\n  textureType: 8\n",
    );
    write_file(r, "Assets/a_normal.png", b"p");
    meta(
        r,
        "Assets/a_normal.png",
        G_HERO_N,
        "TextureImporter:\n  textureType: 0\n",
    );
    let sprites = inspect_sprites(r).unwrap();
    let a = sprites.iter().find(|s| s.path == "Assets/a.png").unwrap();
    assert_eq!(a.normal_map_path.as_deref(), Some("Assets/a_normal.png"));
    assert!(!a.normal_map_linked_in_meta);
    assert_eq!(a.normal_map_type_ok, Some(false));
}

#[test]
fn an_aif_clip_is_listed_with_the_other_sounds() {
    let dir = fixture();
    write_file(dir.path(), "Assets/hit.aif", b"a");
    meta(
        dir.path(),
        "Assets/hit.aif",
        "abababababababababababababababab",
        "AudioImporter:\n",
    );
    let clips = inspect_audio(dir.path()).unwrap();
    assert!(clips.iter().any(|c| c.extension == "aif"));
}

#[test]
fn audio_lists_clips_with_warnings_and_references() {
    let dir = fixture();
    let clips = inspect_audio(dir.path()).unwrap();
    assert_eq!(clips.len(), 2);
    let step = clips.iter().find(|c| c.extension == "ogg").unwrap();
    assert_eq!(step.force_to_mono, Some(false));
    assert_eq!(step.referenced_by, ["Assets/Scenes/Main.unity"]);
    assert_eq!(step.warnings.len(), 1);
    let music = clips.iter().find(|c| c.extension == "wav").unwrap();
    assert_eq!(music.load_type, Some(0));
    assert_eq!(music.warnings.len(), 1);
}

#[test]
fn missing_assets_dir_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    assert!(inspect_health(dir.path()).is_err());
}

const G_SHEET: &str = "aaaa0000000000000000000000000001";
const G_SCRIPT: &str = "aaaa0000000000000000000000000002";
const G_BASE: &str = "aaaa0000000000000000000000000003";
const G_VARIANT: &str = "aaaa0000000000000000000000000004";
const G_ANIM: &str = "aaaa0000000000000000000000000005";

const BASE_PREFAB: &str = "%YAML 1.1\r\n%TAG !u! tag:unity3d.com,2011:\r\n--- !u!1 &100\r\nGameObject:\r\n  m_Component:\r\n  - component: {fileID: 101}\r\n  - component: {fileID: 102}\r\n  - component: {fileID: 103}\r\n  - component: {fileID: 104}\r\n  - component: {fileID: 105}\r\n  m_Layer: 3\r\n  m_Name: Hero\r\n  m_TagString: Player\r\n  m_IsActive: 1\r\n--- !u!4 &101\r\nTransform:\r\n  m_GameObject: {fileID: 100}\r\n  m_LocalRotation: {x: -0, y: -0, z: -0, w: 1}\r\n  m_LocalPosition: {x: 1, y: 2, z: 0}\r\n  m_LocalScale: {x: 2, y: 2, z: 1}\r\n  m_Children:\r\n  - {fileID: 201}\r\n  m_Father: {fileID: 0}\r\n--- !u!212 &102\r\nSpriteRenderer:\r\n  m_GameObject: {fileID: 100}\r\n  m_SortingOrder: 4\r\n  m_FlipX: 0\r\n  m_Sprite: {fileID: 100, guid: aaaa0000000000000000000000000001, type: 3}\r\n--- !u!61 &103\r\nBoxCollider2D:\r\n  m_GameObject: {fileID: 100}\r\n  m_Enabled: 1\r\n  m_IsTrigger: 0\r\n  m_Offset: {x: 0.5, y: 0}\r\n  m_Size: {x: 1, y: 3}\r\n--- !u!114 &104\r\nMonoBehaviour:\r\n  m_GameObject: {fileID: 100}\r\n  m_Script: {fileID: 11500000, guid: aaaa0000000000000000000000000002, type: 3}\r\n  speed: 3.5\r\n  label: hi\r\n--- !u!114 &105\r\nMonoBehaviour:\r\n  m_GameObject: {fileID: 100}\r\n  m_Script: {fileID: 0}\r\n--- !u!1 &200\r\nGameObject:\r\n  m_Component:\r\n  - component: {fileID: 201}\r\n  m_Name: Child\r\n  m_IsActive: 1\r\n--- !u!4 &201\r\nTransform:\r\n  m_GameObject: {fileID: 200}\r\n  m_LocalPosition: {x: 1, y: 0, z: 0}\r\n  m_LocalScale: {x: 1, y: 1, z: 1}\r\n  m_Children: []\r\n  m_Father: {fileID: 101}\r\n";

const VARIANT_PREFAB: &str = "%YAML 1.1\n%TAG !u! tag:unity3d.com,2011:\n--- !u!1001 &9\nPrefabInstance:\n  m_Modification:\n    m_TransformParent: {fileID: 0}\n    m_Modifications:\n    - target: {fileID: 100, guid: aaaa0000000000000000000000000003, type: 3}\n      propertyPath: m_Name\n      value: Hero Red\n      objectReference: {fileID: 0}\n    - target: {fileID: 101, guid: aaaa0000000000000000000000000003, type: 3}\n      propertyPath: m_LocalPosition.x\n      value: 4\n      objectReference: {fileID: 0}\n  m_SourcePrefab: {fileID: 100100000, guid: aaaa0000000000000000000000000003, type: 3}\n";

const SHEET_META: &str = "TextureImporter:\n  spritePixelsToUnits: 16\n  spriteSheet:\n    sprites:\n    - name: hero_0\n      rect:\n        x: 16\n        y: 8\n        width: 16\n        height: 24\n      pivot: {x: 0.5, y: 0}\n      internalID: 100\n    - name: hero_1\n      rect:\n        x: 0\n        y: 0\n        width: 16\n        height: 16\n      pivot: {x: 0.5, y: 0.5}\n      internalID: -77\n";

const ANIM: &str = "%YAML 1.1\n%TAG !u! tag:unity3d.com,2011:\n--- !u!74 &7400000\nAnimationClip:\n  m_Name: Run\n  m_FloatCurves:\n  - curve:\n      serializedVersion: 2\n      m_Curve:\n      - serializedVersion: 3\n        time: 0\n        value: 0.5\n      - serializedVersion: 3\n        time: 0.2\n        value: 1.5\n    attribute: m_Offset.x\n    path: Hit\n    classID: 61\n  - curve:\n      m_Curve:\n      - time: 0\n        value: 9\n    attribute: m_LocalPosition.x\n    path: Hit\n    classID: 4\n  m_PPtrCurves:\n  - curve:\n    - time: 0\n      value: {fileID: 100, guid: aaaa0000000000000000000000000001, type: 3}\n    - time: 0.1\n      value: {fileID: -77, guid: aaaa0000000000000000000000000001, type: 3}\n    attribute: m_Sprite\n    path: \n    classID: 212\n  m_SampleRate: 10\n  m_AnimationClipSettings:\n    m_StartTime: 0\n    m_StopTime: 0.2\n    m_LoopTime: 1\n  m_Events:\n  - time: 0.1\n    functionName: Step\n    data: left\n    objectReferenceParameter: {fileID: 0}\n    floatParameter: 0.5\n    intParameter: 2\n    messageOptions: 0\n";

fn prefab_project() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write_file(r, "Assets/hero.png", b"png");
    meta(r, "Assets/hero.png", G_SHEET, SHEET_META);
    write_file(r, "Assets/Scripts/Move.cs", b"class Move {}");
    meta(r, "Assets/Scripts/Move.cs", G_SCRIPT, "MonoImporter:\n");
    write_file(r, "Assets/Prefabs/Hero.prefab", BASE_PREFAB.as_bytes());
    meta(r, "Assets/Prefabs/Hero.prefab", G_BASE, "PrefabImporter:\n");
    write_file(r, "Assets/Prefabs/Red.prefab", VARIANT_PREFAB.as_bytes());
    meta(
        r,
        "Assets/Prefabs/Red.prefab",
        G_VARIANT,
        "PrefabImporter:\n",
    );
    write_file(r, "Assets/Anim/Run.anim", ANIM.as_bytes());
    meta(r, "Assets/Anim/Run.anim", G_ANIM, "NativeFormatImporter:\n");
    dir
}

fn patch(file_id: &str, property_path: &str, value: &str) -> PrefabFieldPatch {
    PrefabFieldPatch {
        file_id: file_id.into(),
        property_path: property_path.into(),
        value: value.into(),
    }
}

#[test]
fn lists_prefabs_with_variant_and_missing_scripts() {
    let dir = prefab_project();
    let index = ProjectIndex::build(dir.path()).unwrap();
    let list = list_prefabs(dir.path(), &index);
    let hero = list
        .iter()
        .find(|p| p.path.ends_with("Hero.prefab"))
        .unwrap();
    assert_eq!(hero.root_name, "Hero");
    assert!(!hero.is_variant);
    assert_eq!((hero.game_object_count, hero.component_count), (2, 6));
    assert_eq!(hero.missing_script_count, 1);
    let red = list
        .iter()
        .find(|p| p.path.ends_with("Red.prefab"))
        .unwrap();
    assert!(red.is_variant);
    assert_eq!(red.root_name, "Hero Red");
    assert_eq!(
        red.source_prefab_path.as_deref(),
        Some("Assets/Prefabs/Hero.prefab")
    );
}

#[test]
fn inspects_hierarchy_gizmos_and_overrides() {
    let dir = prefab_project();
    let index = ProjectIndex::build(dir.path()).unwrap();
    let detail = inspect_prefab(dir.path(), &index, "Assets/Prefabs/Hero.prefab").unwrap();
    let hero = &detail.nodes[0];
    assert_eq!(
        (hero.name.as_str(), hero.tag.as_str(), hero.layer),
        ("Hero", "Player", 3)
    );
    assert_eq!(hero.children_ids, ["200"]);
    assert_eq!(hero.local_scale, [2.0, 2.0, 1.0]);
    let child = &detail.nodes[1];
    assert_eq!(child.parent_file_id.as_deref(), Some("100"));
    let mono = hero.components.iter().find(|c| c.file_id == "104").unwrap();
    assert_eq!(mono.script_path.as_deref(), Some("Assets/Scripts/Move.cs"));
    assert!(mono
        .fields
        .iter()
        .any(|f| f.name == "speed" && f.kind == PrefabFieldKind::Number));
    assert!(hero
        .components
        .iter()
        .any(|c| c.file_id == "105" && c.missing_script));
    let sprite = detail
        .gizmos
        .iter()
        .find(|g| g.kind == PrefabGizmoKind::Sprite)
        .unwrap();
    let slice = sprite.sprite.as_ref().unwrap();
    assert_eq!(slice.sprite_name.as_deref(), Some("hero_0"));
    assert_eq!(
        slice.rect.as_ref().map(|r| (r.x, r.y, r.width, r.height)),
        Some((16.0, 8.0, 16.0, 24.0))
    );
    assert_eq!(slice.pixels_per_unit, 16.0);
    let child_box = detail
        .gizmos
        .iter()
        .find(|g| g.kind == PrefabGizmoKind::Box)
        .unwrap();
    assert_eq!(
        (child_box.x, child_box.y, child_box.width, child_box.height),
        (2.0, 2.0, 2.0, 6.0)
    );
    let variant = inspect_prefab(dir.path(), &index, "Assets/Prefabs/Red.prefab").unwrap();
    assert_eq!(variant.overrides.len(), 2);
    assert_eq!(variant.overrides[1].property_path, "m_LocalPosition.x");
    assert_eq!(variant.overrides[1].target_file_id, "101");
}

#[test]
fn patch_dry_run_leaves_the_file_and_apply_preserves_everything_else() {
    let dir = prefab_project();
    let file = dir.path().join("Assets/Prefabs/Hero.prefab");
    let patches = [
        patch("100", "m_Name", "Hero: Two"),
        patch("101", "m_LocalPosition.x", "-3.5"),
        patch("103", "m_IsTrigger", "true"),
        patch("103", "m_Size.y", "4"),
        patch("104", "speed", "9"),
        patch("102", "m_SortingOrder", "7"),
    ];
    let dry = patch_prefab(dir.path(), "Assets/Prefabs/Hero.prefab", &patches, true).unwrap();
    assert_eq!(dry.applied, 6);
    assert!(dry
        .diff
        .contains("-  m_Name: Hero\n+  m_Name: 'Hero: Two'\n"));
    assert_eq!(fs::read(&file).unwrap(), BASE_PREFAB.as_bytes());
    let done = patch_prefab(dir.path(), "Assets/Prefabs/Hero.prefab", &patches, false).unwrap();
    assert_eq!(done.applied, 6);
    let text = fs::read_to_string(&file).unwrap();
    let expected = BASE_PREFAB
        .replace("m_Name: Hero\r\n", "m_Name: 'Hero: Two'\r\n")
        .replace(
            "m_LocalPosition: {x: 1, y: 2",
            "m_LocalPosition: {x: -3.5, y: 2",
        )
        .replace("m_IsTrigger: 0", "m_IsTrigger: 1")
        .replace("m_Size: {x: 1, y: 3}", "m_Size: {x: 1, y: 4}")
        .replace("speed: 3.5", "speed: 9")
        .replace("m_SortingOrder: 4", "m_SortingOrder: 7");
    assert_eq!(text, expected);
    assert!(fs::read_dir(file.parent().unwrap())
        .unwrap()
        .all(|entry| !entry
            .unwrap()
            .file_name()
            .to_string_lossy()
            .ends_with(".tmp")));
}

#[test]
fn patch_updates_a_variant_override_value() {
    let dir = prefab_project();
    let rel = "Assets/Prefabs/Red.prefab";
    let by_instance = [patch("9", "101:m_LocalPosition.x", "8")];
    let result = patch_prefab(dir.path(), rel, &by_instance, false).unwrap();
    assert_eq!(result.applied, 1);
    let by_target = [patch("100", "m_Name", "Hero Blue")];
    patch_prefab(dir.path(), rel, &by_target, false).unwrap();
    let text = fs::read_to_string(dir.path().join(rel)).unwrap();
    assert_eq!(
        text,
        VARIANT_PREFAB
            .replace("value: 4", "value: 8")
            .replace("value: Hero Red", "value: Hero Blue")
    );
}

#[test]
fn patch_rejects_bad_paths_fields_and_values() {
    let dir = prefab_project();
    let ok = [patch("100", "m_Name", "x")];
    for bad in [
        "Assets/../Assets/Prefabs/Hero.prefab",
        "../Hero.prefab",
        "Assets/Prefabs/Hero.anim",
        "Assets/Prefabs",
        "Prefabs/Hero.prefab",
        "/Assets/Prefabs/Hero.prefab",
        "Assets\\Prefabs\\Hero.prefab",
        "Assets/Prefabs/Missing.prefab",
    ] {
        assert!(patch_prefab(dir.path(), bad, &ok, true).is_err(), "{bad}");
    }
    let rel = "Assets/Prefabs/Hero.prefab";
    for bad in [
        patch("100", "m_Missing", "1"),
        patch("999", "m_Name", "1"),
        patch("101", "m_LocalPosition.x", "abc"),
        patch("101", "m_LocalPosition", "1"),
        patch("103", "m_IsTrigger", "maybe"),
        patch("100", "m_Name", "a\nb"),
    ] {
        assert!(
            patch_prefab(dir.path(), rel, std::slice::from_ref(&bad), true).is_err(),
            "{bad:?}"
        );
    }
    assert_eq!(
        fs::read(dir.path().join(rel)).unwrap(),
        BASE_PREFAB.as_bytes()
    );
}

#[test]
fn inspects_an_anim_with_slices_events_and_collider_curves() {
    let dir = prefab_project();
    let index = ProjectIndex::build(dir.path()).unwrap();
    let list = list_anims(dir.path(), &index);
    assert_eq!(list.len(), 1);
    let s = &list[0];
    assert_eq!(
        (
            s.name.as_str(),
            s.frame_count,
            s.event_count,
            s.collider_curve_count
        ),
        ("Run", 2, 1, 1)
    );
    assert!(s.loop_time);
    assert_eq!((s.sample_rate, s.duration_sec), (10.0, 0.2));
    let detail = inspect_anim(dir.path(), &index, "Assets/Anim/Run.anim").unwrap();
    assert_eq!(detail.frames[1].file_id, "-77");
    assert_eq!(detail.frames[1].sprite_name.as_deref(), Some("hero_1"));
    assert_eq!(
        detail.frames[0].texture_path.as_deref(),
        Some("Assets/hero.png")
    );
    assert_eq!(detail.frames[0].pivot, [0.5, 0.0]);
    assert_eq!(detail.events[0].function_name, "Step");
    assert_eq!(
        (
            detail.events[0].string_param.as_str(),
            detail.events[0].int_param
        ),
        ("left", 2)
    );
    assert_eq!(detail.collider_curves[0].attribute, "m_Offset.x");
    assert_eq!(detail.collider_curves[0].keys, [[0.0, 0.5], [0.2, 1.5]]);
    assert!(inspect_anim(dir.path(), &index, "Assets/../Assets/Anim/Run.anim").is_err());
    assert!(inspect_anim(dir.path(), &index, "Assets/Anim/Run.prefab").is_err());
}

#[test]
fn reads_sprite_sheet_slices() {
    let dir = prefab_project();
    let index = ProjectIndex::build(dir.path()).unwrap();
    let sheet = read_sprite_sheet(dir.path(), &index, "Assets/hero.png").unwrap();
    assert_eq!(sheet.slices.len(), 2);
    assert_eq!(sheet.slices[1].internal_id, "-77");
    assert_eq!(sheet.pixels_per_unit, 16.0);
}

const G_CONTROLLER: &str = "bbbb0000000000000000000000000001";

const CONTROLLER: &str = "%YAML 1.1\n%TAG !u! tag:unity3d.com,2011:\n--- !u!91 &9100000\nAnimatorController:\n  m_Name: Visual\n  m_AnimatorParameters:\n  - m_Name: moving\n    m_Type: 4\n    m_DefaultFloat: 0\n    m_DefaultInt: 0\n    m_DefaultBool: 1\n  - m_Name: speed\n    m_Type: 1\n    m_DefaultFloat: 2.5\n    m_DefaultInt: 0\n    m_DefaultBool: 0\n  m_AnimatorLayers:\n  - serializedVersion: 5\n    m_Name: Base Layer\n    m_StateMachine: {fileID: 1100}\n--- !u!1107 &1100\nAnimatorStateMachine:\n  m_Name: Base Layer\n  m_ChildStates:\n  - serializedVersion: 1\n    m_State: {fileID: 1102}\n    m_Position: {x: 200, y: 10, z: 0}\n  - serializedVersion: 1\n    m_State: {fileID: 1103}\n    m_Position: {x: 400, y: 10, z: 0}\n  - serializedVersion: 1\n    m_State: {fileID: 1104}\n    m_Position: {x: 0, y: 90, z: 0}\n  m_AnyStateTransitions: []\n  m_EntryTransitions: []\n  m_DefaultState: {fileID: 1102}\n--- !u!1102 &1102\nAnimatorState:\n  m_Name: Idle\n  m_Speed: 1\n  m_Transitions:\n  - {fileID: 1101}\n  m_Motion: {fileID: 7400000, guid: aaaa0000000000000000000000000005, type: 2}\n--- !u!1102 &1103\nAnimatorState:\n  m_Name: Run\n  m_Speed: 1.5\n  m_Transitions: []\n  m_Motion: {fileID: 7400000, guid: aaaa0000000000000000000000000005, type: 2}\n--- !u!1102 &1104\nAnimatorState:\n  m_Name: Ghost\n  m_Speed: 1\n  m_Transitions: []\n  m_Motion: {fileID: 7400000, guid: 88888888888888888888888888888888, type: 2}\n--- !u!1101 &1101\nAnimatorStateTransition:\n  m_Conditions:\n  - m_ConditionMode: 1\n    m_ConditionEvent: moving\n    m_EventTreshold: 0\n  - m_ConditionMode: 3\n    m_ConditionEvent: bogus\n    m_EventTreshold: 0.5\n  m_DstState: {fileID: 1103}\n  m_IsExit: 0\n  m_HasExitTime: 0\n  m_ExitTime: 0.75\n  m_TransitionDuration: 0.1\n";

#[test]
fn animator_controller_reports_orphans_missing_motion_and_unknown_params() {
    let dir = prefab_project();
    write_file(
        dir.path(),
        "Assets/Anim/Visual.controller",
        CONTROLLER.as_bytes(),
    );
    meta(
        dir.path(),
        "Assets/Anim/Visual.controller",
        G_CONTROLLER,
        "NativeFormatImporter:\n",
    );
    let index = ProjectIndex::build(dir.path()).unwrap();
    let list = list_animators_with_index(dir.path(), &index);
    assert_eq!(list.len(), 1);
    let s = &list[0];
    assert_eq!(
        (
            s.name.as_str(),
            s.layer_count,
            s.param_count,
            s.state_count,
            s.transition_count
        ),
        ("Visual", 1, 2, 3, 1)
    );
    assert_eq!((s.orphan_state_count, s.missing_motion_count), (1, 1));
    let detail =
        inspect_animator_with_index(dir.path(), &index, "Assets/Anim/Visual.controller").unwrap();
    assert_eq!(detail.parameters[0].kind, AnimatorParamKind::Bool);
    assert!(detail.parameters[0].default_bool);
    assert_eq!(detail.parameters[1].default_float, 2.5);
    let layer = &detail.layers[0];
    assert_eq!(layer.default_state.as_deref(), Some("1102"));
    let idle = &layer.states[0];
    assert!(idle.is_default && !idle.is_orphan);
    assert_eq!(idle.motion_path.as_deref(), Some("Assets/Anim/Run.anim"));
    assert_eq!((idle.x, idle.y), (200.0, 10.0));
    assert_eq!(idle.transitions[0].dst_state.as_deref(), Some("1103"));
    assert_eq!(idle.transitions[0].conditions[0].mode, AnimatorMode::If);
    assert_eq!(
        idle.transitions[0].conditions[1].mode,
        AnimatorMode::Greater
    );
    assert!(layer.states[2].is_orphan && layer.states[2].missing_motion);
    let kinds: Vec<AnimatorIssueKind> = detail.issues.iter().map(|i| i.kind).collect();
    for kind in [
        AnimatorIssueKind::OrphanState,
        AnimatorIssueKind::MissingMotion,
        AnimatorIssueKind::UnknownParam,
        AnimatorIssueKind::DeadEndState,
    ] {
        assert!(kinds.contains(&kind), "{kind:?}");
    }
    assert!(inspect_animator_with_index(dir.path(), &index, "Assets/Anim/Run.anim").is_err());
}

const G_QUEST: &str = "cccc0000000000000000000000000001";

fn quest(name: &str, id: &str, reward: u32, extra: &str) -> String {
    format!("%YAML 1.1\n%TAG !u! tag:unity3d.com,2011:\n--- !u!114 &11400000\nMonoBehaviour:\n  m_ObjectHideFlags: 0\n  m_GameObject: {{fileID: 0}}\n  m_Enabled: 1\n  m_Script: {{fileID: 11500000, guid: aaaa0000000000000000000000000002, type: 3}}\n  m_Name: {name}\n  m_EditorClassIdentifier: \n  _id: {id}\n  reward: {reward}\n  steps:\n  - one\n  - two\n{extra}")
}

fn data_project() -> tempfile::TempDir {
    let dir = prefab_project();
    let r = dir.path();
    let rows = [
        ("A", "X", 10, ""),
        ("B", "X", 10, ""),
        ("C", "''", 10, ""),
        (
            "D",
            "Y",
            100,
            "  icon: {fileID: 21300000, guid: 88888888888888888888888888888888, type: 3}\n",
        ),
    ];
    for (i, (name, id, reward, extra)) in rows.iter().enumerate() {
        let rel = format!("Assets/Data/{name}.asset");
        write_file(r, &rel, quest(name, id, *reward, extra).as_bytes());
        meta(
            r,
            &rel,
            &format!("cccc000000000000000000000000010{i}"),
            "NativeFormatImporter:\n",
        );
    }
    let _ = G_QUEST;
    dir
}

#[test]
fn scriptable_table_groups_rows_columns_and_anomalies() {
    let dir = data_project();
    let index = ProjectIndex::build(dir.path()).unwrap();
    let types = list_scriptable_types_with_index(dir.path(), &index);
    assert_eq!(types.len(), 1);
    assert_eq!(
        (
            types[0].script_name.as_str(),
            types[0].count,
            types[0].folders.as_slice()
        ),
        ("Move", 4, ["Assets/Data".to_string()].as_slice())
    );
    assert_eq!(
        types[0].script_path.as_deref(),
        Some("Assets/Scripts/Move.cs")
    );
    assert!(types[0].anomaly_count >= 5);
    let table = inspect_scriptable_table_with_index(dir.path(), &index, "move").unwrap();
    let by_guid =
        inspect_scriptable_table_with_index(dir.path(), &index, &types[0].script_guid).unwrap();
    assert_eq!(table.rows.len(), by_guid.rows.len());
    let names: Vec<&str> = table.columns.iter().map(|c| c.name.as_str()).collect();
    assert!(!names.contains(&"m_Script") && !names.contains(&"m_Enabled"));
    let col = |n: &str| table.columns.iter().find(|c| c.name == n).unwrap();
    assert_eq!(
        (col("reward").kind, col("reward").editable),
        (ScriptableColumnKind::Number, true)
    );
    assert_eq!(
        (col("steps").kind, col("steps").editable),
        (ScriptableColumnKind::List, false)
    );
    assert_eq!(col("icon").kind, ScriptableColumnKind::Ref);
    let row = |n: &str| table.rows.iter().find(|r| r.name == n).unwrap();
    assert_eq!(row("A").fields["reward"], "10");
    assert_eq!(row("A").file_id, "11400000");
    assert!(row("A")
        .anomalies
        .contains(&"duplicate_id:_id=X".to_string()));
    assert!(row("C").anomalies.contains(&"empty_key:_id".to_string()));
    assert!(row("D")
        .anomalies
        .iter()
        .any(|a| a.starts_with("broken_ref:")));
    assert!(row("D")
        .anomalies
        .iter()
        .any(|a| a.starts_with("outlier:reward")));
    assert!(row("B").anomalies.iter().all(|a| !a.starts_with("outlier")));
    assert!(inspect_scriptable_table_with_index(dir.path(), &index, "Nope").is_err());
}

#[test]
fn scriptable_patch_dry_run_apply_and_path_security() {
    let dir = data_project();
    let r = dir.path();
    let before = fs::read_to_string(r.join("Assets/Data/A.asset")).unwrap();
    let edit = [patch("11400000", "reward", "11")];
    let dry = patch_scriptable(r, "Assets/Data/A.asset", &edit, true).unwrap();
    assert!(dry.dry_run && dry.applied == 1 && dry.diff.contains("+  reward: 11"));
    assert_eq!(
        fs::read_to_string(r.join("Assets/Data/A.asset")).unwrap(),
        before
    );
    let done = patch_scriptable(r, "Assets/Data/A.asset", &edit, false).unwrap();
    assert_eq!(done.applied, 1);
    assert_eq!(
        fs::read_to_string(r.join("Assets/Data/A.asset")).unwrap(),
        before.replace("reward: 10", "reward: 11")
    );
    assert!(patch_scriptable(
        r,
        "Assets/Data/A.asset",
        &[patch("11400000", "steps", "x")],
        true
    )
    .is_err());
    assert!(patch_scriptable(
        r,
        "Assets/Data/A.asset",
        &[patch("11400000", "reward", "abc")],
        true
    )
    .is_err());
    fs::write(r.join("outside.asset"), "x").unwrap();
    for bad in [
        "Assets/../outside.asset",
        "../outside.asset",
        "outside.asset",
        "Assets/Prefabs/Hero.prefab",
        "Assets/Data/missing.asset",
        "/Assets/Data/A.asset",
    ] {
        assert!(patch_scriptable(r, bad, &edit, true).is_err(), "{bad}");
    }
}

const TAG_MANAGER: &str = "%YAML 1.1\n%TAG !u! tag:unity3d.com,2011:\n--- !u!78 &1\nTagManager:\n  serializedVersion: 3\n  tags:\n  - Enemy\n  layers:\n  - Default\n  - TransparentFX\n  -\n  m_SortingLayers:\n  - name: Default\n    uniqueID: 0\n    locked: 0\n  - name: Props\n    uniqueID: 3123456789\n    locked: 1\n  m_RenderingLayers:\n  - Default\n";

const SCENE: &str = "%YAML 1.1\n%TAG !u! tag:unity3d.com,2011:\n--- !u!1 &1\nGameObject:\n  m_Name: A\n--- !u!1 &2\nGameObject:\n  m_Name: B\n--- !u!212 &3\nSpriteRenderer:\n  m_SortingLayerID: 3123456789\n--- !u!212 &4\nSpriteRenderer:\n  m_SortingLayerID: 0\n--- !u!212 &9\nSpriteRenderer:\n  m_SortingLayerID: -1171510507\n--- !u!483693784 &5\nTilemapRenderer:\n  m_SortingLayerID: 3123456789\n--- !u!114 &6\nMonoBehaviour:\n  m_Script: {fileID: 11500000, guid: 88888888888888888888888888888888, type: 3}\n--- !u!114 &7\nMonoBehaviour:\n  m_Script: {fileID: 11500000, guid: aaaa0000000000000000000000000002, type: 3}\n  m_LightType: 3\n--- !u!114 &8\nMonoBehaviour:\n  m_Script: {fileID: 0}\n";

const LDTK: &str = r##"{"worldLayout":"Free","defaultGridSize":16,"externalLevels":false,"defs":{"layers":[{"identifier":"Entities","type":"Entities"}],"entities":[{"identifier":"Light"},{"identifier":"Door"}]},"levels":[{"identifier":"R1","uid":10,"worldX":0,"worldY":0,"pxWid":320,"pxHei":240,"__bgColor":"#112233","__neighbours":[{"dir":"e","levelUid":11}],"layerInstances":[{"entityInstances":[{"__identifier":"Light"},{"__identifier":"Door"}],"gridTiles":[{"px":[0,0]}]}]},{"identifier":"R2","uid":11,"worldX":320,"worldY":0,"pxWid":160,"pxHei":240,"__bgColor":null,"__neighbours":[],"layerInstances":null}]}"##;

#[test]
fn scenes_report_tag_manager_scene_usage_and_ldtk_levels() {
    let dir = prefab_project();
    let r = dir.path();
    write_file(
        r,
        "ProjectSettings/TagManager.asset",
        TAG_MANAGER.as_bytes(),
    );
    write_file(r, "Assets/Scenes/Main.unity", SCENE.as_bytes());
    meta(r, "Assets/Scenes/Main.unity", G_SCENE, "DefaultImporter:\n");
    write_file(r, "Assets/Maps/m.ldtk", LDTK.as_bytes());
    meta(
        r,
        "Assets/Maps/m.ldtk",
        "dddd0000000000000000000000000001",
        "DefaultImporter:\n",
    );
    write_file(r, "Assets/Maps/bad.ldtk", b"{not json");
    meta(
        r,
        "Assets/Maps/bad.ldtk",
        "dddd0000000000000000000000000002",
        "DefaultImporter:\n",
    );
    let report = inspect_scenes(r).unwrap();
    let tm = &report.tag_manager;
    assert_eq!(
        (tm.tags.clone(), tm.layers.len()),
        (vec!["Enemy".to_string()], 2)
    );
    assert_eq!(tm.sorting_layers[1].name, "Props");
    assert_eq!(tm.sorting_layers[1].unique_id, "3123456789");
    assert!(tm.sorting_layers[1].locked);
    assert_eq!(report.scenes.len(), 1);
    let scene = &report.scenes[0];
    assert_eq!(
        (
            scene.game_object_count,
            scene.sprite_renderer_count,
            scene.tilemap_count
        ),
        (2, 3, 1)
    );
    assert_eq!((scene.light2d_count, scene.missing_script_count), (1, 2));
    assert_eq!(scene.sorting_layer_usage["Props"], 3);
    assert_eq!(scene.sorting_layer_usage["Default"], 1);
    let bad = &report.ldtk_maps[0];
    assert!(bad.path.ends_with("bad.ldtk") && bad.error.is_some());
    let map = &report.ldtk_maps[1];
    assert_eq!(
        (
            map.world_layout.as_deref(),
            map.default_grid_size,
            map.external_levels
        ),
        (Some("Free"), Some(16), false)
    );
    assert_eq!(map.layer_defs[0].kind, "Entities");
    assert_eq!(map.entity_defs.len(), 2);
    let (a, b) = (&map.levels[0], &map.levels[1]);
    assert_eq!(
        (a.uid, a.px_wid, a.entity_count, a.light_entity_count),
        (10, 320, 2, 1)
    );
    assert_eq!(a.neighbours, [11]);
    assert_eq!(a.bg_color.as_deref(), Some("#112233"));
    assert_eq!(
        (b.world_x, b.entity_count, b.bg_color.clone()),
        (320, 0, None)
    );
}

fn png_bytes(width: u32, height: u32, pixels: &[[u8; 4]]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    let flat: Vec<u8> = pixels.iter().flatten().copied().collect();
    writer.write_image_data(&flat).unwrap();
    writer.finish().unwrap();
    out
}

fn palette_project() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    let hero = png_bytes(
        2,
        2,
        &[
            [17, 17, 17, 255],
            [255, 255, 255, 255],
            [255, 0, 0, 255],
            [255, 255, 255, 128],
        ],
    );
    write_file(r, "Assets/hero.png", &hero);
    meta(
        r,
        "Assets/hero.png",
        G_HERO,
        "TextureImporter:\n  textureType: 8\n",
    );
    write_file(r, "Assets/hero_n.png", &hero);
    meta(
        r,
        "Assets/hero_n.png",
        G_HERO_N,
        "TextureImporter:\n  textureType: 1\n",
    );
    write_file(
        r,
        "Assets/Palettes/db.gpl",
        b"GIMP Palette\nName: db\n#\n 17 17 17 dark\n255 255 255 white\n",
    );
    write_file(
        r,
        "Assets/Palettes/mini.hex",
        b"#111111\nffffff\nnot a color\n",
    );
    write_file(r, "mono.pal", b"JASC-PAL\n0100\n2\n0 0 0\n255 255 255\n");
    dir
}

#[test]
fn palette_flags_partial_alpha_and_off_palette_pixels() {
    let dir = palette_project();
    let options = PaletteOptions {
        custom_palette: Some(vec!["#111".to_string(), "#ffffff".to_string()]),
        ..PaletteOptions::default()
    };
    let report = inspect_palette(dir.path(), &options).unwrap();
    assert_eq!(report.mode, PaletteMode::Custom);
    assert_eq!(report.active_palette, ["#111111", "#ffffff"]);
    assert_eq!(report.summary.sprites_scanned, 1);
    let sprite = &report.sprites[0];
    assert_eq!(sprite.path, "Assets/hero.png");
    assert_eq!((sprite.width, sprite.height), (2, 2));
    assert_eq!(sprite.unique_colors, 3);
    assert_eq!(sprite.opaque_pixels, 3);
    assert_eq!(sprite.partial_alpha_pixels, 1);
    assert_eq!(sprite.off_palette_pixels, 1);
    assert_eq!(sprite.off_palette_samples, ["#ff0000"]);
    assert_eq!(report.summary.sprites_with_partial_alpha, 1);
    assert_eq!(report.summary.total_off_palette_pixels, 1);
    assert_eq!(report.dominant_colors.len(), 3);
}

#[test]
fn palette_tolerance_and_extracted_mode() {
    let dir = palette_project();
    let near = PaletteOptions {
        custom_palette: Some(vec![
            "#111111".to_string(),
            "#ffffff".to_string(),
            "#fa0000".to_string(),
        ]),
        tolerance: 6,
        ..PaletteOptions::default()
    };
    let report = inspect_palette(dir.path(), &near).unwrap();
    assert_eq!(report.summary.total_off_palette_pixels, 0);
    let extracted = inspect_palette(dir.path(), &PaletteOptions::default()).unwrap();
    assert_eq!(extracted.mode, PaletteMode::Extracted);
    assert_eq!(extracted.active_palette.len(), 3);
    assert_eq!(extracted.sprites[0].off_palette_pixels, 0);
}

#[test]
fn palette_files_are_discovered_and_loadable() {
    let dir = palette_project();
    let report = inspect_palette(dir.path(), &PaletteOptions::default()).unwrap();
    let found: Vec<(&str, usize)> = report
        .palette_sources
        .iter()
        .map(|s| (s.path.as_str(), s.color_count))
        .collect();
    assert_eq!(
        found,
        [
            ("Assets/Palettes/db.gpl", 2),
            ("Assets/Palettes/mini.hex", 2),
            ("mono.pal", 2)
        ]
    );
    let from_file = PaletteOptions {
        palette_file: Some("Assets/Palettes/db.gpl".to_string()),
        ..PaletteOptions::default()
    };
    let report = inspect_palette(dir.path(), &from_file).unwrap();
    assert_eq!(report.mode, PaletteMode::File);
    assert_eq!(report.summary.total_off_palette_pixels, 1);
    for bad in ["../x.gpl", "Assets/hero.png", "/abs.gpl", "Assets/none.gpl"] {
        let options = PaletteOptions {
            palette_file: Some(bad.to_string()),
            ..PaletteOptions::default()
        };
        assert!(inspect_palette(dir.path(), &options).is_err(), "{bad}");
    }
    assert!(parse_palette_colors("#12345").is_err());
}

#[test]
fn build_footprint_scenes_version_and_report_status() {
    let dir = fixture();
    let r = dir.path();
    write_file(
        r,
        "ProjectSettings/ProjectVersion.txt",
        b"m_EditorVersion: 6000.0.23f1\nm_EditorVersionWithRevision: 6000.0.23f1 (abc)\n",
    );
    write_file(
        r,
        "ProjectSettings/EditorBuildSettings.asset",
        format!("%YAML 1.1\nEditorBuildSettings:\n  m_Scenes:\n  - enabled: 1\n    path: Assets/Scenes/Main.unity\n    guid: {G_SCENE}\n  - enabled: 0\n    path: Assets/Scenes/Off.unity\n    guid: {G_GONE}\n").as_bytes(),
    );
    let report = inspect_build(r).unwrap();
    assert_eq!(report.unity_version.as_deref(), Some("6000.0.23f1"));
    assert_eq!(report.build_scenes.len(), 2);
    assert!(report.build_scenes[0].enabled && !report.build_scenes[1].enabled);
    assert_eq!(report.build_scenes[0].guid, G_SCENE);
    assert!(!report.has_build_report && report.last_build.is_none());
    assert_eq!(report.top_assets[0].path, "Assets/Audio/music.wav");
    assert!(report.top_assets[0].is_unused);
    assert_eq!(report.top_assets[0].category, "Audio");
    assert!(report.unused_assets >= 1 && report.unused_bytes >= 3 * 1024 * 1024);
    assert_eq!(report.categories.len(), 10);
    let share: f64 = report.categories.iter().map(|c| c.share_pct).sum();
    assert!((share - 100.0).abs() < 1.0, "{share}");
    write_file(
        r,
        "Library/LastBuild.buildreport",
        b"%YAML 1.1\nsummary:\n  platform: 19\n  totalSize: 4096\n  totalTimeSeconds: 12.5\n",
    );
    let report = inspect_build(r).unwrap();
    assert!(report.has_build_report);
    let last = report.last_build.unwrap();
    assert_eq!(last.total_size_bytes, Some(4096));
    assert_eq!(last.total_time_sec, Some(12.5));
    write_file(r, "Library/LastBuild.buildreport", [0u8, 1, 2, 3]);
    let report = inspect_build(r).unwrap();
    assert_eq!(report.build_report_size_bytes, Some(4));
    assert!(report.last_build.is_none());
}

#[test]
fn profiler_snapshots_round_trip_and_cap_at_one_hundred() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("unity-profiler/px.json");
    assert!(load_profiler_snapshots(&file).unwrap().is_empty());
    for index in 0..105 {
        let snapshot = ProfilerSnapshot {
            timestamp: format!("t{index}"),
            label: "run".to_string(),
            frame_time_ms: index as f32,
            gc_alloc_kb: 1.0,
            fps: None,
            memory_mb: Some(10.0),
            draw_calls: Some(3),
        };
        append_profiler_snapshot(&file, snapshot).unwrap();
    }
    let all = load_profiler_snapshots(&file).unwrap();
    assert_eq!(all.len(), 100);
    assert_eq!(all[0].timestamp, "t5");
    assert_eq!(all[99].timestamp, "t104");
}

#[test]
fn an_unreadable_profiler_history_is_never_overwritten() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("px.json");
    std::fs::write(&file, "[{ truncated").unwrap();
    let snapshot = ProfilerSnapshot {
        timestamp: "t0".to_string(),
        label: "run".to_string(),
        frame_time_ms: 1.0,
        gc_alloc_kb: 1.0,
        fps: None,
        memory_mb: None,
        draw_calls: None,
    };
    assert!(append_profiler_snapshot(&file, snapshot).is_err());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "[{ truncated");
}

#[test]
fn index_cache_keeps_the_index_until_a_file_changes() {
    let dir = fixture();
    let root = dir.path();
    let mut cache = IndexCache::default();
    let first = cache.load(root).unwrap();
    assert!(std::sync::Arc::ptr_eq(&first, &cache.load(root).unwrap()));
    write_file(
        root,
        "Assets/Prefabs/Hero.prefab",
        format!(
            "%YAML 1.1
--- !u!1 &1
  sfx: {{fileID: 1, guid: {G_SFX}, type: 3}}
"
        )
        .as_bytes(),
    );
    fs::remove_file(root.join("Packages/com.x/Thing.mat.meta")).unwrap();
    let second = cache.load(root).unwrap();
    let fresh = ProjectIndex::build(root).unwrap();
    assert!(!std::sync::Arc::ptr_eq(&first, &second));
    assert_eq!(second.references, fresh.references);
    assert_eq!(second.broken, fresh.broken);
    assert_eq!(second.missing_scripts, fresh.missing_scripts);
}

#[test]
fn an_unreadable_scene_or_prefab_is_listed_with_its_error() {
    let dir = fixture();
    let r = dir.path();
    write_file(
        r,
        "Assets/Scenes/Level..v2.unity",
        b"%YAML 1.1\n--- !u!1 &1\nGameObject:\n  m_Name: A\n",
    );
    write_file(r, "Assets/Scenes/Binary.unity", [0xff, 0xfe]);
    write_file(r, "Assets/Prefabs/Binary.prefab", [0xff, 0xfe]);
    for (rel, guid) in [
        ("Assets/Scenes/Level..v2.unity", "a".repeat(32)),
        ("Assets/Scenes/Binary.unity", "b".repeat(32)),
        ("Assets/Prefabs/Binary.prefab", "c".repeat(32)),
    ] {
        meta(r, rel, &guid, "DefaultImporter:\n");
    }

    let report = inspect_scenes(r).unwrap();
    let scene = |name: &str| {
        report
            .scenes
            .iter()
            .find(|s| s.path.ends_with(name))
            .unwrap()
    };
    let dotted = scene("Level..v2.unity");
    assert_eq!((dotted.game_object_count, &dotted.error), (1, &None));
    let binary = scene("Binary.unity").error.as_deref().unwrap();
    assert!(binary.contains("not UTF-8"), "{binary}");
    let index = ProjectIndex::build(r).unwrap();
    let prefab = list_prefabs(r, &index)
        .into_iter()
        .find(|p| p.path.ends_with("Binary.prefab"))
        .unwrap();
    assert!(prefab.error.unwrap().contains("not UTF-8"));
}

#[test]
fn a_palette_file_without_a_color_is_refused() {
    let dir = palette_project();
    write_file(dir.path(), "empty.hex", b"\n");
    let options = PaletteOptions {
        palette_file: Some("empty.hex".to_string()),
        ..PaletteOptions::default()
    };
    let error = inspect_palette(dir.path(), &options).unwrap_err();
    assert!(error.to_string().contains("holds no color"), "{error}");
}

#[test]
fn a_prefab_component_with_an_engine_script_is_not_missing() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write_file(
        r,
        "Assets/Ui.prefab",
        b"%YAML 1.1\n--- !u!1 &1\nGameObject:\n  m_Component:\n  - component: {fileID: 2}\n  m_Name: Ui\n--- !u!114 &2\nMonoBehaviour:\n  m_GameObject: {fileID: 1}\n  m_Script: {fileID: 11500000, guid: 0000000000000000f000000000000000, type: 3}\n",
    );
    meta(r, "Assets/Ui.prefab", G_BASE, "PrefabImporter:\n");
    let index = ProjectIndex::build(r).unwrap();
    let list = list_prefabs(r, &index);
    assert_eq!(
        (list[0].component_count, list[0].missing_script_count),
        (1, 0)
    );
}

#[test]
fn palette_text_without_a_color_is_no_custom_palette() {
    let custom = |text| PaletteOptions::from_text(Some(text), None).map(|o| o.custom_palette);
    assert_eq!(custom(" , ").unwrap(), None);
    assert_eq!(custom("#FFF").unwrap(), Some(vec!["#ffffff".to_string()]));
    assert!(custom("zz").is_err());
}

#[test]
fn a_palette_in_a_folder_unity_ignores_is_not_proposed() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write_file(r, "root.hex", b"ffffff");
    write_file(r, "Assets/kept.hex", b"ffffff");
    write_file(r, "Assets/Samples~/hidden.hex", b"ffffff");
    let index = ProjectIndex::build(r).unwrap();
    let report = inspect_palette_with_index(r, &index, &PaletteOptions::default()).unwrap();
    let paths: Vec<&str> = report
        .palette_sources
        .iter()
        .map(|s| s.path.as_str())
        .collect();
    assert_eq!(paths, ["Assets/kept.hex", "root.hex"]);
}

#[test]
fn a_table_of_one_type_does_not_read_the_assets_of_another_script() {
    let dir = data_project();
    let r = dir.path();
    let other = "cccc0000000000000000000000000200";
    write_file(r, "Assets/Scripts/Other.cs", b"class Other {}");
    meta(r, "Assets/Scripts/Other.cs", other, "MonoImporter:\n");
    let asset = format!(
        "%YAML 1.1\n--- !u!114 &11400000\nMonoBehaviour:\n  m_Script: {{fileID: 11500000, guid: {other}, type: 3}}\n  m_Name: Z\n"
    );
    write_file(r, "Assets/Data/Z.asset", asset.as_bytes());
    meta(
        r,
        "Assets/Data/Z.asset",
        "cccc0000000000000000000000000201",
        "NativeFormatImporter:\n",
    );
    let index = ProjectIndex::build(r).unwrap();
    let z = index.find_path("Assets/Data/Z.asset").unwrap();
    let a = index.find_path("Assets/Data/A.asset").unwrap();
    let named = |query| scriptables::scripts_named(&index, query);
    assert!(!scriptables::may_hold(&index, z, &named("move")));
    assert!(scriptables::may_hold(&index, z, &named("other")));
    assert!(scriptables::may_hold(&index, a, &named("Move")));
    let table = inspect_scriptable_table_with_index(r, &index, "Other").unwrap();
    assert_eq!(table.rows.len(), 1);
}

#[test]
fn a_table_of_a_package_type_keeps_the_assets_that_use_project_scripts() {
    let dir = data_project();
    let r = dir.path();
    let package = "dddd0000000000000000000000000300";
    let asset = format!(
        "%YAML 1.1\n--- !u!114 &11400000\nMonoBehaviour:\n  m_Script: {{fileID: 11500000, guid: {package}, type: 3}}\n  m_Name: R\n  m_EditorClassIdentifier: Pkg::RendererData\n--- !u!114 &2\nMonoBehaviour:\n  m_Script: {{fileID: 11500000, guid: {G_SCRIPT}, type: 3}}\n"
    );
    write_file(r, "Assets/Data/R.asset", asset.as_bytes());
    meta(
        r,
        "Assets/Data/R.asset",
        "dddd0000000000000000000000000301",
        "NativeFormatImporter:\n",
    );
    let index = ProjectIndex::build(r).unwrap();
    for query in ["RendererData", package] {
        let table = inspect_scriptable_table_with_index(r, &index, query).unwrap();
        assert_eq!(table.rows.len(), 1);
    }
}
