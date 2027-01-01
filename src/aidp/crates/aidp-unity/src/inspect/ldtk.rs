//! `.ldtk` maps, through the serde mirror of the fields read from them.

use super::models::ldtk_entity_def::LdtkEntityDef;
use super::models::ldtk_layer_def::LdtkLayerDef;
use super::models::ldtk_level_summary::LdtkLevelSummary;
use super::models::ldtk_map::LdtkMap;
use serde::Deserialize;
use std::path::Path;

const MAX_LDTK_BYTES: u64 = 256 * 1024 * 1024;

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

pub(super) fn read_ldtk(root: &Path, path: &str, size: u64) -> LdtkMap {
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
