//! Tags, layers and sorting layers of `TagManager.asset`.

use super::models::sorting_layer::SortingLayer;
use super::models::tag_manager::TagManager;
use super::units::{id_of, parse_doc, split_docs, text_of};
use serde_yaml::Value;
use std::path::Path;

const TAG_MANAGER: &str = "ProjectSettings/TagManager.asset";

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

pub(super) fn read_tag_manager(root: &Path) -> TagManager {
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
