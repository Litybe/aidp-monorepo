use super::prefab_gizmo_2d::PrefabGizmo2D;
use super::prefab_node::PrefabNode;
use super::prefab_override::PrefabOverride;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PrefabDetail {
    pub path: String,
    pub guid: String,
    pub root_name: String,
    pub is_variant: bool,
    pub source_prefab_path: Option<String>,
    pub missing_script_count: usize,
    pub nodes: Vec<PrefabNode>,
    pub overrides: Vec<PrefabOverride>,
    pub gizmos: Vec<PrefabGizmo2D>,
}
