use super::*;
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

fn put(root: &Path, rel: &str, content: &[u8]) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn meta(root: &Path, rel: &str, guid: &str, importer: &str) {
    put(
        root,
        &format!("{rel}.meta"),
        format!("fileFormatVersion: 2\nguid: {guid}\n{importer}").as_bytes(),
    );
}

fn fixture() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    put(r, "Assets/hero.png", b"png");
    meta(r, "Assets/hero.png", G_HERO, &format!(
        "TextureImporter:\n  secondarySpriteTextures:\n  - name: _NormalMap\n    texture: {{fileID: 2800000, guid: {G_HERO_N}, type: 3}}\n  spritePixelsToUnits: 16\n  textureSettings:\n    filterMode: 1\n  textureCompression: 1\n  textureType: 8\n"));
    put(r, "Assets/hero_n.png", b"png");
    meta(
        r,
        "Assets/hero_n.png",
        G_HERO_N,
        "TextureImporter:\n  textureType: 1\n",
    );
    put(r, "Assets/Prefabs/Hero.prefab", format!(
        "%YAML 1.1\n--- !u!114 &1\nMonoBehaviour:\n  m_Script: {{fileID: 0}}\n  sprite: {{fileID: 21300000, guid: {G_HERO}, type: 3}}\n  other: {{fileID: 1, guid: {G_GONE}, type: 3}}\n  builtin: {{fileID: 10, guid: 0000000000000000f000000000000000, type: 0}}\n  pkg: {{fileID: 1, guid: {G_PKG}, type: 3}}\n").as_bytes());
    meta(
        r,
        "Assets/Prefabs/Hero.prefab",
        G_PREFAB,
        "PrefabImporter:\n  userData:\n",
    );
    put(r, "Assets/Scenes/Main.unity", format!("%YAML 1.1\n--- !u!1 &1\n  prefab: {{fileID: 1, guid: {G_PREFAB}, type: 3}}\n  clip: {{fileID: 8300000, guid: {G_SFX}, type: 3}}\n").as_bytes());
    meta(r, "Assets/Scenes/Main.unity", G_SCENE, "DefaultImporter:\n");
    put(r, "Assets/Audio/music.wav", &[0u8; 3 * 1024 * 1024]);
    meta(
        r,
        "Assets/Audio/music.wav",
        G_BIG,
        "AudioImporter:\n  defaultSettings:\n    loadType: 0\n  forceToMono: 0\n",
    );
    put(r, "Assets/Audio/step.ogg", b"ogg");
    meta(
        r,
        "Assets/Audio/step.ogg",
        G_SFX,
        "AudioImporter:\n  forceToMono: 0\n  defaultSettings:\n    loadType: 1\n",
    );
    put(r, "Assets/Unused/orphan.png", &[0u8; 100]);
    meta(
        r,
        "Assets/Unused/orphan.png",
        G_ORPHAN,
        "TextureImporter:\n  textureType: 0\n",
    );
    put(r, "Assets/Resources/dyn.png", b"x");
    meta(
        r,
        "Assets/Resources/dyn.png",
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        "TextureImporter:\n",
    );
    put(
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
    put(r, "Assets/a.png", b"p");
    meta(
        r,
        "Assets/a.png",
        G_HERO,
        "TextureImporter:\n  textureType: 8\n",
    );
    put(r, "Assets/a_normal.png", b"p");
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
    put(r, "Assets/hero.png", b"png");
    meta(r, "Assets/hero.png", G_SHEET, SHEET_META);
    put(r, "Assets/Scripts/Move.cs", b"class Move {}");
    meta(r, "Assets/Scripts/Move.cs", G_SCRIPT, "MonoImporter:\n");
    put(r, "Assets/Prefabs/Hero.prefab", BASE_PREFAB.as_bytes());
    meta(r, "Assets/Prefabs/Hero.prefab", G_BASE, "PrefabImporter:\n");
    put(r, "Assets/Prefabs/Red.prefab", VARIANT_PREFAB.as_bytes());
    meta(
        r,
        "Assets/Prefabs/Red.prefab",
        G_VARIANT,
        "PrefabImporter:\n",
    );
    put(r, "Assets/Anim/Run.anim", ANIM.as_bytes());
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
        .any(|f| f.name == "speed" && f.kind == "number"));
    assert!(hero
        .components
        .iter()
        .any(|c| c.file_id == "105" && c.missing_script));
    let sprite = detail.gizmos.iter().find(|g| g.kind == "sprite").unwrap();
    let slice = sprite.sprite.as_ref().unwrap();
    assert_eq!(slice.sprite_name.as_deref(), Some("hero_0"));
    assert_eq!(
        slice.rect.as_ref().map(|r| (r.x, r.y, r.width, r.height)),
        Some((16.0, 8.0, 16.0, 24.0))
    );
    assert_eq!(slice.pixels_per_unit, 16.0);
    let child_box = detail.gizmos.iter().find(|g| g.kind == "box").unwrap();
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
    assert!(!file.with_extension("prefab.aidp-tmp").exists());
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
