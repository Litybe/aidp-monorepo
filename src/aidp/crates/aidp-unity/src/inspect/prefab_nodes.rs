//! The GameObjects, components and overrides read from the documents of one prefab.

use super::kinds::PrefabFieldKind;
use super::models::prefab_component::PrefabComponent;
use super::models::prefab_field::PrefabField;
use super::models::prefab_node::PrefabNode;
use super::models::prefab_override::PrefabOverride;
use super::units::{
    file_id, flag, guid_of, id_of, parse_doc, read_yaml_asset, script_is_missing, split_docs,
    text_of, vec3, Parsed, CLASS_GAME_OBJECT, CLASS_MONO_BEHAVIOUR, CLASS_PREFAB_INSTANCE,
    INTERNAL_FIELDS,
};
use super::ProjectIndex;
use crate::error::UnityError;
use aidp_util::paths::file_stem_string;
use serde_json::{json, Value as Json};
use serde_yaml::Value;
use std::collections::HashMap;
use std::path::Path;

pub(super) const PREFAB_EXT: &str = ".prefab";
const CLASS_TRANSFORM: u32 = 4;
const CLASS_RECT_TRANSFORM: u32 = 224;
const NO_ID: &str = "0";

/// What a prefab hierarchy already shows outside the component fields.
const HIERARCHY_FIELDS: [&str; 6] = [
    "serializedVersion",
    "m_Father",
    "m_Children",
    "m_Component",
    "m_LocalEulerAnglesHint",
    "m_ConstrainProportionsScale",
];

fn is_transform(class: u32) -> bool {
    class == CLASS_TRANSFORM || class == CLASS_RECT_TRANSFORM
}

pub(super) fn load_docs(root: &Path, rel: &str) -> Result<Vec<Parsed>, UnityError> {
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

pub(super) fn overrides_of(docs: &[Parsed], index: &ProjectIndex) -> Vec<PrefabOverride> {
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

pub(super) fn build_nodes(docs: &[Parsed], index: &ProjectIndex) -> Vec<PrefabNode> {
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

pub(super) fn missing_scripts(nodes: &[PrefabNode]) -> usize {
    nodes
        .iter()
        .flat_map(|n| &n.components)
        .filter(|c| c.missing_script)
        .count()
}

pub(super) fn names(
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
