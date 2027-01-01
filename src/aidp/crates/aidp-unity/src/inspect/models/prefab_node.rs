use super::prefab_component::PrefabComponent;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PrefabNode {
    pub file_id: String,
    pub transform_file_id: Option<String>,
    pub parent_file_id: Option<String>,
    pub children_ids: Vec<String>,
    pub name: String,
    pub active: bool,
    pub tag: String,
    pub layer: i64,
    pub local_position: [f32; 3],
    pub local_scale: [f32; 3],
    pub components: Vec<PrefabComponent>,
}
