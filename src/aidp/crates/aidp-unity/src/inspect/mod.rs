//! Static inspection of a Unity project's `Assets/`: GUID index, references, import settings.
//! Feeds `aidp unity health|deps|sprites|audio` and the `/api/unity/{health,deps,sprites,audio}` routes.

mod animators;
mod anims;
mod audio;
mod build;
mod health;
mod kinds;
mod palette;
mod prefab_patch;
mod prefabs;
mod scenes;
mod scriptables;
mod sprites;
mod units;

pub use animators::{
    inspect_animator_with_index, list_animators, list_animators_with_index, AnimatorCondition,
    AnimatorDetail, AnimatorIssue, AnimatorLayer, AnimatorParam, AnimatorState, AnimatorSummary,
    AnimatorTransition,
};
pub use anims::{
    inspect_anim, list_anims, AnimDetail, AnimEvent, AnimFloatCurve, AnimFrame, AnimSummary,
};
pub use audio::{inspect_audio, inspect_audio_with_index, AudioClip};
pub use build::{
    append_profiler_snapshot, inspect_build, inspect_build_with_index, load_profiler_snapshots,
    BuildReport, BuildResponse, BuildSceneEntry, CategoryWeight, FolderWeight, HeavyAsset,
    LastBuildSummary, ProfilerSnapshot,
};
pub use health::{
    inspect_dependencies, inspect_dependencies_with_index, inspect_health,
    inspect_health_with_index, HealthIssue, HealthSummary, IssueKind, Severity, UnityAssetDeps,
    UnityHealthReport,
};
pub use kinds::{
    AnimatorIssueKind, AnimatorMode, AnimatorParamKind, PaletteMode, PrefabFieldKind,
    PrefabGizmoKind, ScriptableColumnKind,
};
pub use palette::{
    inspect_palette, inspect_palette_with_index, parse_palette_colors, PaletteColor,
    PaletteOptions, PaletteReport, PaletteSource, PaletteSummary, SpritePalette,
};
pub use prefab_patch::{patch_prefab, PrefabFieldPatch, PrefabPatchResult};
pub use prefabs::{
    inspect_prefab, list_prefabs, PrefabComponent, PrefabDetail, PrefabField, PrefabGizmo2D,
    PrefabNode, PrefabOverride, PrefabSummary,
};
pub use scenes::{
    inspect_scenes, inspect_scenes_with_index, LdtkEntityDef, LdtkLayerDef, LdtkLevelSummary,
    LdtkMap, SceneSummary, ScenesReport, SortingLayer, TagManager,
};
pub use scriptables::{
    inspect_scriptable_table_with_index, list_scriptable_types_with_index, patch_scriptable,
    ScriptableColumn, ScriptableRow, ScriptableTable, ScriptableTypeSummary,
};
pub use sprites::{
    inspect_sprites, inspect_sprites_with_index, read_sprite_sheet, Rect, SpriteInfo, SpriteRef,
    SpriteResolver, SpriteSheet, SpriteSlice,
};

use crate::UnityError;
use regex::Regex;
use serde_yaml::Value;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::Path;
use std::sync::LazyLock;
use walkdir::WalkDir;

const ASSETS_DIR: &str = "Assets";
const META_EXT: &str = ".meta";
/// Folders whose `.meta` only declare GUIDs a project may reference.
const EXTERNAL_DIRS: [&str; 2] = ["Packages", "Library/PackageCache"];
const TEXT_EXTS: [&str; 10] = [
    "unity",
    "prefab",
    "mat",
    "asset",
    "controller",
    "anim",
    "overrideController",
    "playable",
    "spriteatlas",
    "mixer",
];
/// Scenes and prefabs: where a missing script matters.
const SCRIPT_HOLDER_EXTS: [&str; 2] = ["prefab", "unity"];
const YAML_HEADER: &[u8] = b"%YAML";
const MAX_TEXT_BYTES: u64 = 64 * 1024 * 1024;
const BUILTIN_GUIDS: [&str; 3] = [
    "0000000000000000e000000000000000",
    "0000000000000000f000000000000000",
    "00000000000000000000000000000000",
];
const MISSING_SCRIPT: &str = "m_Script: {fileID: 0}";

static GUID_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"guid: ([0-9a-f]{32})").unwrap_or_else(|_| unreachable!("static pattern"))
});

/// Import settings of a texture `.meta`.
#[derive(Debug, Clone, Default)]
pub struct TextureMeta {
    pub texture_type: Option<i64>,
    pub ppu: Option<f64>,
    pub filter_mode: Option<i64>,
    pub compression: Option<i64>,
    /// `(name, guid)` of each secondary sprite texture.
    pub secondary: Vec<(String, String)>,
}

/// Import settings of an audio `.meta`.
#[derive(Debug, Clone, Default)]
pub struct AudioMeta {
    pub load_type: Option<i64>,
    pub force_to_mono: Option<bool>,
    pub compression_format: Option<i64>,
}

/// One asset under `Assets/` (a file or a folder with a `.meta`).
#[derive(Debug, Clone)]
pub struct Asset {
    /// `Assets/...`, `/` separated.
    pub path: String,
    pub guid: String,
    pub size: u64,
    pub is_dir: bool,
    pub texture: Option<TextureMeta>,
    pub audio: Option<AudioMeta>,
}

impl Asset {
    pub fn extension(&self) -> String {
        extension(&self.path)
    }
}

pub(crate) fn extension(path: &str) -> String {
    Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}

/// Everything the inspections read, built once per call.
pub struct ProjectIndex {
    pub assets: Vec<Asset>,
    by_guid: HashMap<String, usize>,
    external: HashSet<String>,
    /// `references[i]`: indexes of the assets `assets[i]` points to.
    pub references: Vec<BTreeSet<usize>>,
    pub referenced_by: Vec<BTreeSet<usize>>,
    /// `(asset, guid)` pairs whose guid is nowhere.
    pub broken: Vec<(usize, String)>,
    pub missing_scripts: Vec<usize>,
}

fn skipped(name: &str) -> bool {
    name.starts_with('.') || name.ends_with('~')
}

fn int(map: &Value, key: &str) -> Option<i64> {
    let sections = [None, Some("defaultSettings"), Some("textureSettings")];
    sections.iter().find_map(|section| {
        let holder = match section {
            Some(name) => map.get(name)?,
            None => map,
        };
        let value = holder.get(key)?;
        value.as_i64().or_else(|| value.as_bool().map(i64::from))
    })
}

fn texture_meta(importer: &Value) -> TextureMeta {
    let secondary = importer
        .get("secondarySpriteTextures")
        .and_then(Value::as_sequence)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let guid = item.get("texture")?.get("guid")?.as_str()?.to_string();
                    let name = item.get("name").and_then(Value::as_str).unwrap_or("");
                    Some((name.to_string(), guid))
                })
                .collect()
        })
        .unwrap_or_default();
    TextureMeta {
        texture_type: int(importer, "textureType"),
        ppu: importer.get("spritePixelsToUnits").and_then(Value::as_f64),
        filter_mode: int(importer, "filterMode"),
        compression: int(importer, "textureCompression"),
        secondary,
    }
}

fn audio_meta(importer: &Value) -> AudioMeta {
    AudioMeta {
        load_type: int(importer, "loadType"),
        force_to_mono: int(importer, "forceToMono").map(|v| v != 0),
        compression_format: int(importer, "compressionFormat"),
    }
}

impl ProjectIndex {
    pub fn build(project_root: &Path) -> Result<Self, UnityError> {
        let assets_root = project_root.join(ASSETS_DIR);
        if !assets_root.is_dir() {
            return Err(UnityError::InvalidValue {
                name: "project",
                value: format!("no Assets folder in {}", project_root.display()),
            });
        }
        let mut assets = Vec::new();
        let mut texts: Vec<(usize, String, String)> = Vec::new();
        let walk = WalkDir::new(&assets_root)
            .follow_links(false)
            .into_iter()
            .filter_entry(|e| e.depth() == 0 || !skipped(&e.file_name().to_string_lossy()));
        for entry in walk.filter_map(Result::ok) {
            let name = entry.file_name().to_string_lossy();
            if entry.path_is_symlink() || !entry.file_type().is_file() || !name.ends_with(META_EXT)
            {
                continue;
            }
            let asset_file = entry.path().with_extension("");
            let Ok(file_meta) = std::fs::symlink_metadata(&asset_file) else {
                continue;
            };
            if file_meta.file_type().is_symlink() {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(entry.path()) else {
                continue;
            };
            let Some(guid) = GUID_RE.captures(&text).map(|c| c[1].to_string()) else {
                continue;
            };
            let quoted = GUID_RE.replace_all(&text, r#"guid: "$1""#);
            let doc: Value = serde_yaml::from_str(&quoted).unwrap_or(Value::Null);
            let rel = asset_file
                .strip_prefix(project_root)
                .unwrap_or(&asset_file)
                .to_string_lossy()
                .replace('\\', "/");
            let index = assets.len();
            let ext = extension(&rel);
            let is_dir = file_meta.is_dir();
            if !is_dir && TEXT_EXTS.iter().any(|t| t.eq_ignore_ascii_case(&ext)) {
                texts.push((index, ext, asset_file.to_string_lossy().into_owned()));
            }
            assets.push(Asset {
                path: rel,
                guid,
                size: if is_dir { 0 } else { file_meta.len() },
                is_dir,
                texture: doc.get("TextureImporter").map(texture_meta),
                audio: doc.get("AudioImporter").map(audio_meta),
            });
        }
        let by_guid: HashMap<String, usize> = assets
            .iter()
            .enumerate()
            .map(|(i, a)| (a.guid.clone(), i))
            .collect();
        let mut index = Self {
            references: vec![BTreeSet::new(); assets.len()],
            referenced_by: vec![BTreeSet::new(); assets.len()],
            external: external_guids(project_root),
            assets,
            by_guid,
            broken: Vec::new(),
            missing_scripts: Vec::new(),
        };
        for (i, ext, file) in texts {
            index.scan_text(i, &ext, &file);
        }
        for i in 0..index.assets.len() {
            let secondary = index.assets[i]
                .texture
                .as_ref()
                .map(|t| t.secondary.clone())
                .unwrap_or_default();
            for (_, guid) in secondary {
                index.link(i, &guid, false);
            }
        }
        Ok(index)
    }

    fn scan_text(&mut self, from: usize, ext: &str, file: &str) {
        let Ok(meta) = std::fs::metadata(file) else {
            return;
        };
        if meta.len() > MAX_TEXT_BYTES {
            return;
        }
        let Ok(bytes) = std::fs::read(file) else {
            return;
        };
        if !bytes.starts_with(YAML_HEADER) {
            return;
        }
        let text = String::from_utf8_lossy(&bytes);
        if SCRIPT_HOLDER_EXTS.contains(&ext) && text.contains(MISSING_SCRIPT) {
            self.missing_scripts.push(from);
        }
        let own = self.assets[from].guid.clone();
        let guids: BTreeSet<&str> = GUID_RE
            .captures_iter(&text)
            .filter_map(|c| c.get(1).map(|m| m.as_str()))
            .filter(|g| *g != own)
            .collect();
        for guid in guids {
            self.link(from, guid, true);
        }
    }

    fn link(&mut self, from: usize, guid: &str, report_broken: bool) {
        if let Some(&to) = self.by_guid.get(guid) {
            if to != from {
                self.references[from].insert(to);
                self.referenced_by[to].insert(from);
            }
        } else if report_broken && !BUILTIN_GUIDS.contains(&guid) && !self.external.contains(guid) {
            self.broken.push((from, guid.to_string()));
        }
    }

    pub fn find_path(&self, path: &str) -> Option<usize> {
        let wanted = path.replace('\\', "/");
        self.assets.iter().position(|a| a.path == wanted)
    }

    pub fn find_guid(&self, guid: &str) -> Option<usize> {
        self.by_guid.get(guid).copied()
    }
}

fn external_guids(project_root: &Path) -> HashSet<String> {
    let mut guids = HashSet::new();
    for dir in EXTERNAL_DIRS {
        for entry in WalkDir::new(project_root.join(dir))
            .follow_links(false)
            .into_iter()
            .filter_map(Result::ok)
            .filter(|e| {
                e.file_type().is_file() && e.file_name().to_string_lossy().ends_with(META_EXT)
            })
        {
            if let Ok(text) = std::fs::read_to_string(entry.path()) {
                if let Some(c) = GUID_RE.captures(&text) {
                    guids.insert(c[1].to_string());
                }
            }
        }
    }
    guids
}

#[cfg(test)]
#[path = "../../tests/unit/inspect_tests.rs"]
mod tests;
