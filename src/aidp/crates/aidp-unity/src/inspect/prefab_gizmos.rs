//! The 2D shapes and sprites of a prefab, placed in its space.

use super::kinds::PrefabGizmoKind;
use super::models::prefab_gizmo_2d::PrefabGizmo2D;
use super::models::prefab_node::PrefabNode;
use super::sprites::SpriteResolver;
use super::units::{flag, guid_of, id_of, vec3, Parsed, CLASS_SPRITE_RENDERER};
use super::ProjectIndex;
use serde_yaml::Value;
use std::collections::HashMap;
use std::path::Path;

const CLASS_BOX: u32 = 61;
const CLASS_CIRCLE: u32 = 58;
const CLASS_CAPSULE: u32 = 70;
const MAX_DEPTH: usize = 64;

fn world_of(nodes: &HashMap<&str, &PrefabNode>, start: &str) -> ([f32; 2], [f32; 2]) {
    let mut chain = Vec::new();
    let mut current = Some(start);
    while let Some(id) = current.filter(|_| chain.len() < MAX_DEPTH) {
        let Some(node) = nodes.get(id) else { break };
        chain.push(*node);
        current = node.parent_file_id.as_deref();
    }
    chain
        .iter()
        .rev()
        .fold(([0.0; 2], [1.0; 2]), |(pos, scale), n| {
            (
                [
                    pos[0] + scale[0] * n.local_position[0],
                    pos[1] + scale[1] * n.local_position[1],
                ],
                [scale[0] * n.local_scale[0], scale[1] * n.local_scale[1]],
            )
        })
}

pub(super) fn build_gizmos(
    root: &Path,
    index: &ProjectIndex,
    docs: &[Parsed],
    nodes: &[PrefabNode],
) -> Vec<PrefabGizmo2D> {
    let by_id: HashMap<&str, &PrefabNode> = nodes.iter().map(|n| (n.file_id.as_str(), n)).collect();
    let doc_of: HashMap<&str, &Parsed> = docs.iter().map(|d| (d.file_id.as_str(), d)).collect();
    let mut resolver = SpriteResolver::default();
    let mut gizmos = Vec::new();
    for node in nodes {
        let (pos, scale) = world_of(&by_id, &node.file_id);
        for component in &node.components {
            let kind = match component.class_id {
                CLASS_SPRITE_RENDERER => PrefabGizmoKind::Sprite,
                CLASS_BOX => PrefabGizmoKind::Box,
                CLASS_CIRCLE => PrefabGizmoKind::Circle,
                CLASS_CAPSULE => PrefabGizmoKind::Capsule,
                _ => continue,
            };
            let Some(doc) = doc_of.get(component.file_id.as_str()) else {
                continue;
            };
            let v = &doc.value;
            let offset = vec3(v.get("m_Offset"), [0.0; 3]);
            let size = vec3(v.get("m_Size"), [0.0; 3]);
            let radius = v.get("m_Radius").and_then(Value::as_f64).unwrap_or(0.0) as f32;
            let sprite = v
                .get("m_Sprite")
                .filter(|_| kind == PrefabGizmoKind::Sprite)
                .and_then(|s| Some((guid_of(s)?, id_of(s.get("fileID")?)?)))
                .and_then(|(guid, id)| resolver.resolve(root, index, &guid, &id));
            let is_sprite = kind == PrefabGizmoKind::Sprite;
            gizmos.push(PrefabGizmo2D {
                node_file_id: node.file_id.clone(),
                component_file_id: component.file_id.clone(),
                kind,
                x: pos[0] + if is_sprite { 0.0 } else { offset[0] * scale[0] },
                y: pos[1] + if is_sprite { 0.0 } else { offset[1] * scale[1] },
                width: size[0].abs() * scale[0].abs(),
                height: size[1].abs() * scale[1].abs(),
                radius: radius * scale[0].abs().max(scale[1].abs()),
                vertical: v.get("m_Direction").and_then(Value::as_i64).unwrap_or(0) == 0,
                is_trigger: flag(v.get("m_IsTrigger"), false),
                enabled: flag(v.get("m_Enabled"), true),
                scale,
                sorting_order: v.get("m_SortingOrder").and_then(Value::as_i64).unwrap_or(0),
                flip_x: flag(v.get("m_FlipX"), false),
                flip_y: flag(v.get("m_FlipY"), false),
                sprite,
            });
        }
    }
    gizmos
}
