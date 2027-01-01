use crate::inspect::kinds::PrefabGizmoKind;
use crate::inspect::sprites::SpriteRef;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PrefabGizmo2D {
    pub node_file_id: String,
    pub component_file_id: String,
    pub kind: PrefabGizmoKind,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub radius: f32,
    pub vertical: bool,
    pub is_trigger: bool,
    pub enabled: bool,
    pub scale: [f32; 2],
    pub sorting_order: i64,
    pub flip_x: bool,
    pub flip_y: bool,
    pub sprite: Option<SpriteRef>,
}
