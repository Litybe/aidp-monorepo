use serde::Serialize;
use std::collections::BTreeMap;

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
