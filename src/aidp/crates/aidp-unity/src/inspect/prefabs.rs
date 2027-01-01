use super::kinds::{PrefabFieldKind, PrefabGizmoKind};
use super::sprites::SpriteResolver;
use super::units::{
    file_id, flag, guid_of, id_of, invalid, parse_doc, read_yaml_asset, script_is_missing,
    split_docs, text_of, vec3, Parsed, CLASS_GAME_OBJECT, CLASS_MONO_BEHAVIOUR,
    CLASS_PREFAB_INSTANCE, CLASS_SPRITE_RENDERER, INTERNAL_FIELDS,
};
use super::{ProjectIndex, SpriteRef};
use crate::UnityError;
use aidp_util::paths::file_stem_string;
use rayon::prelude::*;
use serde::Serialize;
use serde_json::{json, Value as Json};
use serde_yaml::Value;
use std::collections::HashMap;
use std::path::Path;

pub(super) const PREFAB_EXT: &str = ".prefab";
const CLASS_TRANSFORM: u32 = 4;
const CLASS_RECT_TRANSFORM: u32 = 224;
const CLASS_BOX: u32 = 61;
const CLASS_CIRCLE: u32 = 58;
const CLASS_CAPSULE: u32 = 70;
const NO_ID: &str = "0";
const MAX_DEPTH: usize = 64;
/// What a prefab hierarchy already shows outside the component fields.
const HIERARCHY_FIELDS: [&str; 6] = [
    "serializedVersion",
    "m_Father",
    "m_Children",
    "m_Component",
    "m_LocalEulerAnglesHint",
    "m_ConstrainProportionsScale",
];

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PrefabSummary {
    pub path: String,
    pub guid: String,
    pub root_name: String,
    pub is_variant: bool,
    pub source_prefab_path: Option<String>,
    pub game_object_count: usize,
    pub component_count: usize,
    pub missing_script_count: usize,
    pub size_bytes: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PrefabField {
    pub name: String,
    pub kind: PrefabFieldKind,
    #[cfg_attr(
        feature = "ts",
        ts(type = "number | boolean | string | { x?: number; y?: number; z?: number }")
    )]
    pub value: Json,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PrefabComponent {
    pub file_id: String,
    pub class_id: u32,
    pub type_name: String,
    pub script_path: Option<String>,
    pub missing_script: bool,
    pub fields: Vec<PrefabField>,
}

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

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PrefabOverride {
    pub prefab_instance_id: String,
    pub target_file_id: String,
    pub property_path: String,
    pub value: String,
    pub object_reference: Option<String>,
}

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

fn is_transform(class: u32) -> bool {
    class == CLASS_TRANSFORM || class == CLASS_RECT_TRANSFORM
}

fn load_docs(root: &Path, rel: &str) -> Result<Vec<Parsed>, UnityError> {
    let text = read_yaml_asset(root, rel, PREFAB_EXT)?;
    Ok(split_docs(&text).iter().filter_map(parse_doc).collect())
}

fn scalar_json(value: &Value) -> Option<(PrefabFieldKind, Json)> {
    match value {
        Value::Bool(b) => Some((PrefabFieldKind::Bool, json!(b))),
        Value::Number(n) => Some((PrefabFieldKind::Number, json!(n))),
        Value::String(s) => Some((PrefabFieldKind::String, json!(s))),
        Value::Mapping(_) => {
            let axes = ["x", "y", "z"];
            let map = value.as_mapping()?;
            let numeric = !map.is_empty()
                && map
                    .iter()
                    .all(|(k, v)| k.as_str().is_some_and(|k| axes.contains(&k)) && v.is_number());
            numeric.then(|| (PrefabFieldKind::Vector, json!(value)))
        }
        _ => None,
    }
}

fn component_of(doc: &Parsed, index: &ProjectIndex) -> PrefabComponent {
    let script = doc.value.get("m_Script");
    let (script_path, missing) = if doc.class == CLASS_MONO_BEHAVIOUR {
        let guid = script.and_then(guid_of);
        let path = guid
            .as_deref()
            .and_then(|g| index.find_guid(g))
            .map(|i| index.assets[i].path.clone());
        let missing = guid.as_deref().is_none_or(|g| script_is_missing(g, index));
        (path, missing)
    } else {
        (None, false)
    };
    let fields = doc
        .value
        .as_mapping()
        .map(|map| {
            map.iter()
                .filter_map(|(k, v)| {
                    let name = k.as_str()?;
                    if INTERNAL_FIELDS.contains(&name)
                        || HIERARCHY_FIELDS.contains(&name)
                        || name == "m_LocalRotation"
                    {
                        return None;
                    }
                    let (kind, value) = scalar_json(v)?;
                    Some(PrefabField {
                        name: name.to_string(),
                        kind,
                        value,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    PrefabComponent {
        file_id: doc.file_id.clone(),
        class_id: doc.class,
        type_name: doc.type_name.clone(),
        script_path,
        missing_script: missing,
        fields,
    }
}

struct Source {
    path: Option<String>,
    name: Option<String>,
}

fn variant_source(docs: &[Parsed], index: &ProjectIndex) -> Option<Source> {
    let instance = docs.iter().find(|d| {
        d.class == CLASS_PREFAB_INSTANCE
            && d.value
                .get("m_Modification")
                .and_then(|m| file_id(m, "m_TransformParent"))
                .as_deref()
                == Some(NO_ID)
    })?;
    let path = instance
        .value
        .get("m_SourcePrefab")
        .and_then(guid_of)
        .and_then(|g| index.find_guid(&g))
        .map(|i| index.assets[i].path.clone());
    let name = modifications(docs)
        .find(|(_, item)| item.get("propertyPath").map(text_of).as_deref() == Some("m_Name"))
        .map(|(_, item)| item.get("value").map(text_of).unwrap_or_default());
    Some(Source { path, name })
}

/// Each entry of `m_Modifications`, with the prefab instance that holds it.
fn modifications(docs: &[Parsed]) -> impl Iterator<Item = (&Parsed, &Value)> {
    docs.iter()
        .filter(|d| d.class == CLASS_PREFAB_INSTANCE)
        .flat_map(|doc| {
            doc.value
                .get("m_Modification")
                .and_then(|m| m.get("m_Modifications"))
                .and_then(Value::as_sequence)
                .into_iter()
                .flatten()
                .map(move |item| (doc, item))
        })
}

fn overrides_of(docs: &[Parsed], index: &ProjectIndex) -> Vec<PrefabOverride> {
    modifications(docs)
        .map(|(doc, item)| {
            let reference = item.get("objectReference");
            let reference_text = reference.and_then(|r| {
                let id = id_of(r.get("fileID")?).filter(|id| id != NO_ID)?;
                Some(
                    guid_of(r)
                        .and_then(|g| index.find_guid(&g))
                        .map_or(id, |i| index.assets[i].path.clone()),
                )
            });
            PrefabOverride {
                prefab_instance_id: doc.file_id.clone(),
                target_file_id: file_id(item, "target").unwrap_or_default(),
                property_path: item.get("propertyPath").map(text_of).unwrap_or_default(),
                value: item.get("value").map(text_of).unwrap_or_default(),
                object_reference: reference_text,
            }
        })
        .collect()
}

fn build_nodes(docs: &[Parsed], index: &ProjectIndex) -> Vec<PrefabNode> {
    let by_id: HashMap<&str, &Parsed> = docs.iter().map(|d| (d.file_id.as_str(), d)).collect();
    let transform_of: HashMap<String, &Parsed> = docs
        .iter()
        .filter(|d| is_transform(d.class))
        .filter_map(|d| Some((file_id(&d.value, "m_GameObject")?, d)))
        .collect();
    let go_of_transform: HashMap<&str, String> = transform_of
        .iter()
        .map(|(go, t)| (t.file_id.as_str(), go.clone()))
        .collect();
    docs.iter()
        .filter(|d| d.class == CLASS_GAME_OBJECT && !d.stripped)
        .map(|go| {
            let transform = transform_of.get(&go.file_id).copied();
            let go_for = |reference: &str| go_of_transform.get(reference).cloned();
            let components = go
                .value
                .get("m_Component")
                .and_then(Value::as_sequence)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(|item| file_id(item, "component"))
                        .filter_map(|id| by_id.get(id.as_str()).copied())
                        .map(|doc| component_of(doc, index))
                        .collect()
                })
                .unwrap_or_default();
            PrefabNode {
                file_id: go.file_id.clone(),
                transform_file_id: transform.map(|t| t.file_id.clone()),
                parent_file_id: transform
                    .and_then(|t| file_id(&t.value, "m_Father"))
                    .and_then(|f| go_for(&f)),
                children_ids: transform
                    .and_then(|t| t.value.get("m_Children"))
                    .and_then(Value::as_sequence)
                    .map(|items| {
                        items
                            .iter()
                            .filter_map(|c| id_of(c.get("fileID")?))
                            .filter_map(|id| go_for(&id))
                            .collect()
                    })
                    .unwrap_or_default(),
                name: go.value.get("m_Name").map(text_of).unwrap_or_default(),
                active: flag(go.value.get("m_IsActive"), true),
                tag: go.value.get("m_TagString").map(text_of).unwrap_or_default(),
                layer: go.value.get("m_Layer").and_then(Value::as_i64).unwrap_or(0),
                local_position: transform
                    .map_or([0.0; 3], |t| vec3(t.value.get("m_LocalPosition"), [0.0; 3])),
                local_scale: transform
                    .map_or([1.0; 3], |t| vec3(t.value.get("m_LocalScale"), [1.0; 3])),
                components,
            }
        })
        .collect()
}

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

fn build_gizmos(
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

fn missing_scripts(nodes: &[PrefabNode]) -> usize {
    nodes
        .iter()
        .flat_map(|n| &n.components)
        .filter(|c| c.missing_script)
        .count()
}

fn names(
    docs: &[Parsed],
    nodes: &[PrefabNode],
    path: &str,
    index: &ProjectIndex,
) -> (String, bool, Option<String>) {
    let source = variant_source(docs, index);
    let root_node = nodes.iter().find(|n| n.parent_file_id.is_none());
    let root_name = root_node
        .map(|n| n.name.clone())
        .or_else(|| source.as_ref().and_then(|s| s.name.clone()))
        .unwrap_or_else(|| file_stem_string(Path::new(path)));
    let source_path = source.as_ref().and_then(|s| s.path.clone());
    (root_name, source.is_some(), source_path)
}

/// Every prefab under `Assets/` with its counts.
pub fn list_prefabs(root: &Path, index: &ProjectIndex) -> Vec<PrefabSummary> {
    index
        .assets
        .par_iter()
        .filter(|a| !a.is_dir && a.path.ends_with(PREFAB_EXT))
        .map(|asset| {
            let (docs, error) = match load_docs(root, &asset.path) {
                Ok(docs) => (docs, None),
                Err(error) => (Vec::new(), Some(error.to_string())),
            };
            let nodes = build_nodes(&docs, index);
            let (root_name, is_variant, source_prefab_path) =
                names(&docs, &nodes, &asset.path, index);
            PrefabSummary {
                path: asset.path.clone(),
                guid: asset.guid.clone(),
                root_name,
                is_variant,
                source_prefab_path,
                game_object_count: nodes.len(),
                component_count: nodes.iter().map(|n| n.components.len()).sum(),
                missing_script_count: missing_scripts(&nodes),
                size_bytes: asset.size,
                error,
            }
        })
        .collect()
}

/// The hierarchy, overrides and 2D gizmos of the prefab `rel_path`.
pub fn inspect_prefab(
    root: &Path,
    index: &ProjectIndex,
    rel_path: &str,
) -> Result<PrefabDetail, UnityError> {
    let docs = load_docs(root, rel_path)?;
    let asset = index
        .find_path(rel_path)
        .map(|i| &index.assets[i])
        .ok_or_else(|| invalid("path", rel_path))?;
    let nodes = build_nodes(&docs, index);
    let (root_name, is_variant, source_prefab_path) = names(&docs, &nodes, rel_path, index);
    Ok(PrefabDetail {
        path: asset.path.clone(),
        guid: asset.guid.clone(),
        root_name,
        is_variant,
        source_prefab_path,
        missing_script_count: missing_scripts(&nodes),
        overrides: overrides_of(&docs, index),
        gizmos: build_gizmos(root, index, &docs, &nodes),
        nodes,
    })
}
