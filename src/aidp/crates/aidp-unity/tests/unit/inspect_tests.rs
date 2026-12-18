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
    // hero_n is referenced by the meta of hero.png; hero.png by the prefab.
    assert!(!has(IssueKind::UnusedAsset, "Assets/hero_n.png"));
    // music.wav has no reference either.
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
