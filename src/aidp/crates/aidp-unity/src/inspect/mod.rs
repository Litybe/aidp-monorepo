//! Static inspection of a Unity project's `Assets/`: GUID index, references, import settings.
//! Feeds `aidp unity health|deps|sprites|audio` and the `/api/unity/{health,deps,sprites,audio}` routes.

mod animators;
mod anims;
mod asset_kind;
mod audio;
mod build;
mod health;
mod index_cache;
mod kinds;
mod palette;
mod prefab_patch;
mod prefabs;
mod scenes;
mod scriptables;
mod sprites;
mod texture_type;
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
pub use index_cache::IndexCache;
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

use crate::assets::ASSETS_DIR;
use crate::models::constants::diff::META_SUFFIX;
use crate::UnityError;
use aidp_util::paths::to_forward_slashes;
use index_cache::{Entry, Listing, Parsed};
use serde_yaml::Value;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;
use units::{parse_yaml, GUID_QUOTE_RE};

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
pub(super) const YAML_HEADER: &[u8] = b"%YAML";
const MAX_TEXT_BYTES: u64 = 64 * 1024 * 1024;
const BUILTIN_GUIDS: [&str; 3] = [
    "0000000000000000e000000000000000",
    "0000000000000000f000000000000000",
    "00000000000000000000000000000000",
];
const MISSING_SCRIPT: &str = "m_Script: {fileID: 0}";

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

/// What one asset `.meta` declares.
struct Meta {
    guid: String,
    texture: Option<TextureMeta>,
    audio: Option<AudioMeta>,
}

/// The GUIDs one Unity YAML file points to.
struct TextRefs {
    guids: Vec<String>,
    missing_script: bool,
}

/// What was read from disk, by file.
#[derive(Default)]
struct ParsedFiles {
    metas: Parsed<Option<Arc<Meta>>>,
    texts: Parsed<Option<Arc<TextRefs>>>,
    external: Parsed<Option<String>>,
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
    by_path: HashMap<String, usize>,
    external: HashSet<String>,
    /// `references[i]`: indexes of the assets `assets[i]` points to.
    pub references: Vec<BTreeSet<usize>>,
    pub referenced_by: Vec<BTreeSet<usize>>,
    /// `(asset, guid)` pairs whose guid is nowhere, in asset order.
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
        let listing = Listing::read(project_root)?;
        Ok(Self::assemble(
            project_root,
            &listing,
            &mut ParsedFiles::default(),
        ))
    }

    fn assemble(project_root: &Path, listing: &Listing, files: &mut ParsedFiles) -> Self {
        let by_path: HashMap<&Path, &Entry> = listing
            .assets
            .iter()
            .map(|entry| (entry.path.as_path(), entry))
            .collect();
        let (metas, sources): (Vec<&Entry>, Vec<&Entry>) = listing
            .assets
            .iter()
            .filter(|entry| entry.is_file() && is_meta(&entry.path))
            .filter_map(|meta| {
                let source = *by_path.get(meta.path.with_extension("").as_path())?;
                (!source.is_symlink).then_some((meta, source))
            })
            .unzip();
        let parsed = files.metas.refresh(&metas, read_meta);
        let mut assets = Vec::new();
        let mut texts: Vec<&Entry> = Vec::new();
        let mut text_owners = Vec::new();
        for (source, meta) in sources.into_iter().zip(parsed) {
            let Some(meta) = meta else {
                continue;
            };
            let rel = to_forward_slashes(
                &source
                    .path
                    .strip_prefix(project_root)
                    .unwrap_or(&source.path)
                    .to_string_lossy(),
            );
            let ext = extension(&rel);
            if !source.is_dir
                && source.stamp.0 <= MAX_TEXT_BYTES
                && TEXT_EXTS.iter().any(|t| t.eq_ignore_ascii_case(&ext))
            {
                texts.push(source);
                text_owners.push(assets.len());
            }
            assets.push(Asset {
                path: rel,
                guid: meta.guid.clone(),
                size: if source.is_dir { 0 } else { source.stamp.0 },
                is_dir: source.is_dir,
                texture: meta.texture.clone(),
                audio: meta.audio.clone(),
            });
        }
        let references = files.texts.refresh(&texts, read_text_refs);
        let packages: Vec<&Entry> = listing
            .external
            .iter()
            .filter(|entry| entry.is_file() && is_meta(&entry.path))
            .collect();
        let by_guid: HashMap<String, usize> = assets
            .iter()
            .enumerate()
            .map(|(i, a)| (a.guid.clone(), i))
            .collect();
        let by_path: HashMap<String, usize> = assets
            .iter()
            .enumerate()
            .map(|(i, a)| (a.path.clone(), i))
            .collect();
        let mut index = Self {
            references: vec![BTreeSet::new(); assets.len()],
            referenced_by: vec![BTreeSet::new(); assets.len()],
            external: files
                .external
                .refresh(&packages, read_guid)
                .into_iter()
                .flatten()
                .collect(),
            assets,
            by_guid,
            by_path,
            broken: Vec::new(),
            missing_scripts: Vec::new(),
        };
        for (from, found) in text_owners.into_iter().zip(references) {
            let Some(found) = found else {
                continue;
            };
            if found.missing_script {
                index.missing_scripts.push(from);
            }
            let own = index.assets[from].guid.clone();
            for guid in found.guids.iter().filter(|g| **g != own) {
                index.link(from, guid, true);
            }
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
        index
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
        self.by_path.get(&to_forward_slashes(path)).copied()
    }

    /// The part of `broken` that belongs to `assets[at]`.
    pub(super) fn broken_of(&self, at: usize) -> &[(usize, String)] {
        let start = self.broken.partition_point(|(from, _)| *from < at);
        let end = self.broken.partition_point(|(from, _)| *from <= at);
        &self.broken[start..end]
    }

    pub fn find_guid(&self, guid: &str) -> Option<usize> {
        self.by_guid.get(guid).copied()
    }
}

fn is_meta(path: &Path) -> bool {
    path.to_string_lossy().ends_with(META_SUFFIX)
}

fn guid_in(text: &str) -> Option<String> {
    GUID_QUOTE_RE.captures(text).map(|c| c[1].to_string())
}

fn read_guid(path: &Path) -> Option<String> {
    guid_in(&std::fs::read_to_string(path).ok()?)
}

fn read_meta(path: &Path) -> Option<Arc<Meta>> {
    let text = std::fs::read_to_string(path).ok()?;
    let guid = guid_in(&text)?;
    let doc = parse_yaml(&text);
    Some(Arc::new(Meta {
        guid,
        texture: doc.get("TextureImporter").map(texture_meta),
        audio: doc.get("AudioImporter").map(audio_meta),
    }))
}

fn read_text_refs(file: &Path) -> Option<Arc<TextRefs>> {
    let bytes = std::fs::read(file).ok()?;
    if !bytes.starts_with(YAML_HEADER) {
        return None;
    }
    let text = String::from_utf8_lossy(&bytes);
    let ext = extension(&file.to_string_lossy());
    let guids: BTreeSet<&str> = GUID_QUOTE_RE
        .captures_iter(&text)
        .filter_map(|c| c.get(1).map(|m| m.as_str()))
        .collect();
    Some(Arc::new(TextRefs {
        guids: guids.into_iter().map(str::to_string).collect(),
        missing_script: SCRIPT_HOLDER_EXTS.contains(&ext.as_str()) && text.contains(MISSING_SCRIPT),
    }))
}

#[cfg(test)]
#[path = "../../tests/unit/inspect_tests.rs"]
mod tests;
