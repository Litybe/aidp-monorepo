use super::ldtk_entity_def::LdtkEntityDef;
use super::ldtk_layer_def::LdtkLayerDef;
use super::ldtk_level_summary::LdtkLevelSummary;
use serde::Serialize;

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
