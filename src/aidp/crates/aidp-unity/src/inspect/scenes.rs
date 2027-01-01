use super::units::{id_of, parse_doc, read_yaml_asset, split_docs, text_of};
use super::{ProjectIndex, UnityError, BUILTIN_GUIDS};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_yaml::Value;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::LazyLock;

const SCENE_EXT: &str = ".unity";
const LDTK_EXT: &str = ".ldtk";
const TAG_MANAGER: &str = "ProjectSettings/TagManager.asset";
const CLASS_GAME_OBJECT: u32 = 1;
const CLASS_SPRITE_RENDERER: u32 = 212;
const CLASS_TILEMAP_RENDERER: u32 = 483_693_784;
const CLASS_MONO_BEHAVIOUR: u32 = 114;
const LIGHT_MARKERS: [&str; 3] = ["Light2D", "m_LightType", "m_Light2DProvider"];
const MAX_LDTK_BYTES: u64 = 256 * 1024 * 1024;

static SORTING_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"m_SortingLayerID: (-?\d+)").unwrap_or_else(|_| unreachable!("static pattern"))
});
static SCRIPT_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"m_Script: \{fileID: (-?\d+)(?:, guid: ([0-9a-f]{32}))?")
        .unwrap_or_else(|_| unreachable!("static pattern"))
});

#[derive(Debug, Clone, Default, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SortingLayer {
    pub name: String,
    pub unique_id: String,
    pub locked: bool,
}

#[derive(Debug, Clone, Default, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct TagManager {
    pub tags: Vec<String>,
    pub layers: Vec<String>,
    pub sorting_layers: Vec<SortingLayer>,
    pub rendering_layers: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SceneSummary {
    pub path: String,
    pub guid: String,
    pub size_bytes: u64,
    pub game_object_count: usize,
    pub sprite_renderer_count: usize,
    pub tilemap_count: usize,
    pub light2d_count: usize,
    pub missing_script_count: usize,
    pub sorting_layer_usage: BTreeMap<String, usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct LdtkLayerDef {
    pub identifier: String,
    #[serde(rename = "type")]
    pub kind: String,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct LdtkEntityDef {
    pub identifier: String,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(rename = "LdtkLevel"))]
pub struct LdtkLevelSummary {
    pub identifier: String,
    pub uid: i64,
    pub world_x: i64,
    pub world_y: i64,
    pub px_wid: i64,
    pub px_hei: i64,
    pub bg_color: Option<String>,
    pub neighbours: Vec<i64>,
    pub entity_count: usize,
    pub light_entity_count: usize,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct LdtkMap {
    pub path: String,
    pub size_bytes: u64,
    pub world_layout: Option<String>,
    pub default_grid_size: Option<i64>,
    pub external_levels: bool,
    pub layer_defs: Vec<LdtkLayerDef>,
    pub entity_defs: Vec<LdtkEntityDef>,
    pub levels: Vec<LdtkLevelSummary>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ScenesReport {
    pub tag_manager: TagManager,
    pub scenes: Vec<SceneSummary>,
    pub ldtk_maps: Vec<LdtkMap>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawLdtk {
    #[serde(rename = "worldLayout")]
    world_layout: Option<String>,
    #[serde(rename = "defaultGridSize")]
    default_grid_size: Option<i64>,
    #[serde(rename = "externalLevels")]
    external_levels: bool,
    defs: RawDefs,
    levels: Vec<RawLevel>,
    worlds: Vec<RawWorld>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawWorld {
    levels: Vec<RawLevel>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawDefs {
    layers: Vec<RawDef>,
    entities: Vec<RawDef>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawDef {
    identifier: String,
    #[serde(rename = "type")]
    kind: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawLevel {
    identifier: String,
    uid: i64,
    #[serde(rename = "worldX")]
    world_x: i64,
    #[serde(rename = "worldY")]
    world_y: i64,
    #[serde(rename = "pxWid")]
    px_wid: i64,
    #[serde(rename = "pxHei")]
    px_hei: i64,
    #[serde(rename = "__bgColor")]
    bg_color: Option<String>,
    #[serde(rename = "__neighbours")]
    neighbours: Vec<RawNeighbour>,
    #[serde(rename = "layerInstances")]
    layer_instances: Option<Vec<RawLayer>>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawNeighbour {
    #[serde(rename = "levelUid")]
    level_uid: Option<i64>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawLayer {
    #[serde(rename = "entityInstances")]
    entity_instances: Vec<RawEntity>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawEntity {
    #[serde(rename = "__identifier")]
    identifier: String,
}

fn strings(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_sequence)
        .map(|items| {
            items
                .iter()
                .map(text_of)
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

fn read_tag_manager(root: &Path) -> TagManager {
    let Ok(text) = std::fs::read_to_string(root.join(TAG_MANAGER)) else {
        return TagManager::default();
    };
    let Some(parsed) = split_docs(&text)
        .iter()
        .filter_map(parse_doc)
        .find(|p| p.type_name == "TagManager")
    else {
        return TagManager::default();
    };
    let value = &parsed.value;
    let sorting_layers = value
        .get("m_SortingLayers")
        .and_then(Value::as_sequence)
        .map(|items| {
            items
                .iter()
                .map(|l| SortingLayer {
                    name: l.get("name").map(text_of).unwrap_or_default(),
                    unique_id: l.get("uniqueID").and_then(id_of).unwrap_or_default(),
                    locked: l
                        .get("locked")
                        .is_some_and(|v| v.as_i64().unwrap_or(0) != 0),
                })
                .collect()
        })
        .unwrap_or_default();
    TagManager {
        tags: strings(value.get("tags")),
        layers: strings(value.get("layers")),
        sorting_layers,
        rendering_layers: strings(value.get("m_RenderingLayers")),
    }
}

fn scene_summary(
    root: &Path,
    index: &ProjectIndex,
    at: usize,
    names: &BTreeMap<String, String>,
) -> SceneSummary {
    let asset = &index.assets[at];
    let (text, error) = match read_yaml_asset(root, &asset.path, SCENE_EXT) {
        Ok(text) => (text, None),
        Err(error) => (String::new(), Some(error.to_string())),
    };
    let mut scene = SceneSummary {
        path: asset.path.clone(),
        guid: asset.guid.clone(),
        size_bytes: asset.size,
        game_object_count: 0,
        sprite_renderer_count: 0,
        tilemap_count: 0,
        light2d_count: 0,
        missing_script_count: 0,
        sorting_layer_usage: BTreeMap::new(),
        error,
    };
    for doc in split_docs(&text).iter().filter(|d| !d.stripped) {
        match doc.class {
            CLASS_GAME_OBJECT => scene.game_object_count += 1,
            CLASS_SPRITE_RENDERER | CLASS_TILEMAP_RENDERER => {
                if doc.class == CLASS_SPRITE_RENDERER {
                    scene.sprite_renderer_count += 1;
                } else {
                    scene.tilemap_count += 1;
                }
                let id = SORTING_RE
                    .captures(doc.body)
                    .and_then(|c| c[1].parse::<i64>().ok())
                    .map_or(0, |id| id.rem_euclid(1 << 32))
                    .to_string();
                let name = names.get(&id).cloned().unwrap_or_else(|| format!("#{id}"));
                *scene.sorting_layer_usage.entry(name).or_default() += 1;
            }
            CLASS_MONO_BEHAVIOUR => {
                if LIGHT_MARKERS.iter().any(|m| doc.body.contains(m)) {
                    scene.light2d_count += 1;
                }
                let missing = SCRIPT_RE.captures(doc.body).is_some_and(|c| {
                    match c.get(2).map(|g| g.as_str()) {
                        Some(guid) => {
                            index.find_guid(guid).is_none()
                                && !BUILTIN_GUIDS.contains(&guid)
                                && !index.external.contains(guid)
                        }
                        None => &c[1] == "0",
                    }
                });
                scene.missing_script_count += usize::from(missing);
            }
            _ => {}
        }
    }
    scene
}

fn read_ldtk(root: &Path, path: &str, size: u64) -> LdtkMap {
    let mut map = LdtkMap {
        path: path.to_string(),
        size_bytes: size,
        world_layout: None,
        default_grid_size: None,
        external_levels: false,
        layer_defs: Vec::new(),
        entity_defs: Vec::new(),
        levels: Vec::new(),
        error: None,
    };
    let raw = (size <= MAX_LDTK_BYTES)
        .then(|| std::fs::read(root.join(path)).ok())
        .flatten()
        .map(|bytes| serde_json::from_slice::<RawLdtk>(&bytes));
    let raw = match raw {
        Some(Ok(raw)) => raw,
        Some(Err(error)) => {
            map.error = Some(error.to_string());
            return map;
        }
        None => {
            map.error = Some("unreadable or too large".to_string());
            return map;
        }
    };
    map.world_layout = raw.world_layout;
    map.default_grid_size = raw.default_grid_size;
    map.external_levels = raw.external_levels;
    map.layer_defs = raw
        .defs
        .layers
        .into_iter()
        .map(|d| LdtkLayerDef {
            identifier: d.identifier,
            kind: d.kind,
        })
        .collect();
    map.entity_defs = raw
        .defs
        .entities
        .into_iter()
        .map(|d| LdtkEntityDef {
            identifier: d.identifier,
        })
        .collect();
    let levels = raw
        .levels
        .into_iter()
        .chain(raw.worlds.into_iter().flat_map(|w| w.levels));
    map.levels = levels
        .map(|level| {
            let entities: Vec<&RawEntity> = level
                .layer_instances
                .iter()
                .flatten()
                .flat_map(|l| &l.entity_instances)
                .collect();
            LdtkLevelSummary {
                entity_count: entities.len(),
                light_entity_count: entities
                    .iter()
                    .filter(|e| e.identifier.to_ascii_lowercase().contains("light"))
                    .count(),
                identifier: level.identifier,
                uid: level.uid,
                world_x: level.world_x,
                world_y: level.world_y,
                px_wid: level.px_wid,
                px_hei: level.px_hei,
                bg_color: level.bg_color,
                neighbours: level
                    .neighbours
                    .iter()
                    .filter_map(|n| n.level_uid)
                    .collect(),
            }
        })
        .collect();
    map
}

/// Sorting layers, `.unity` scenes and `.ldtk` maps of the project.
pub fn inspect_scenes_with_index(
    root: &Path,
    index: &ProjectIndex,
) -> Result<ScenesReport, UnityError> {
    let tag_manager = read_tag_manager(root);
    let names: BTreeMap<String, String> = tag_manager
        .sorting_layers
        .iter()
        .map(|l| (l.unique_id.clone(), l.name.clone()))
        .collect();
    let mut scenes = Vec::new();
    let mut ldtk_maps = Vec::new();
    for (at, asset) in index.assets.iter().enumerate().filter(|(_, a)| !a.is_dir) {
        if asset.path.ends_with(SCENE_EXT) {
            scenes.push(scene_summary(root, index, at, &names));
        } else if asset.path.ends_with(LDTK_EXT) {
            ldtk_maps.push(read_ldtk(root, &asset.path, asset.size));
        }
    }
    scenes.sort_by(|a, b| a.path.cmp(&b.path));
    ldtk_maps.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(ScenesReport {
        tag_manager,
        scenes,
        ldtk_maps,
    })
}

pub fn inspect_scenes(root: &Path) -> Result<ScenesReport, UnityError> {
    inspect_scenes_with_index(root, &ProjectIndex::build(root)?)
}
