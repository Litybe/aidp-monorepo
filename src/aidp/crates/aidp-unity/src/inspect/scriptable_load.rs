//! One ScriptableObject `.asset` read as a table row.

use super::kinds::ScriptableColumnKind;
use super::models::scriptable_row::ScriptableRow;
use super::units::{
    guid_of, id_of, parse_doc, read_yaml_asset, split_docs, text_of, CLASS_MONO_BEHAVIOUR,
    INTERNAL_FIELDS,
};
use super::ProjectIndex;
use aidp_util::paths::file_stem_string;
use serde_yaml::Value;
use std::collections::BTreeMap;
use std::path::Path;

pub(super) const ASSET_EXT: &str = ".asset";
const SCRIPT_FILE_ID: &str = "11500000";
const MAX_ASSET_BYTES: u64 = 8 * 1024 * 1024;

pub(super) struct Loaded {
    pub(super) row: ScriptableRow,
    pub(super) kinds: Vec<(String, ScriptableColumnKind)>,
    pub(super) script_guid: String,
    pub(super) class_name: String,
}

fn kind_of(value: &Value) -> ScriptableColumnKind {
    match value {
        Value::Bool(_) => ScriptableColumnKind::Bool,
        Value::Number(_) => ScriptableColumnKind::Number,
        Value::Mapping(_) => ScriptableColumnKind::Ref,
        Value::Sequence(_) => ScriptableColumnKind::List,
        _ => ScriptableColumnKind::String,
    }
}

fn render(value: &Value, index: &ProjectIndex) -> String {
    match value {
        Value::Mapping(_) => match guid_of(value) {
            Some(guid) => index
                .find_guid(&guid)
                .map_or(guid, |i| index.assets[i].path.clone()),
            None => value
                .get("fileID")
                .and_then(id_of)
                .filter(|id| id != "0")
                .map(|id| format!("fileID:{id}"))
                .unwrap_or_default(),
        },
        Value::Sequence(items) => format!("[{} items]", items.len()),
        other => text_of(other),
    }
}

fn class_name(editor_identifier: &str) -> String {
    editor_identifier
        .rsplit(['.', ':'])
        .next()
        .unwrap_or_default()
        .to_string()
}

pub(super) fn load_asset(root: &Path, index: &ProjectIndex, at: usize) -> Option<Loaded> {
    let asset = &index.assets[at];
    if asset.is_dir || !asset.path.ends_with(ASSET_EXT) || asset.size > MAX_ASSET_BYTES {
        return None;
    }
    let text = read_yaml_asset(root, &asset.path, ASSET_EXT).ok()?;
    let docs = split_docs(&text);
    let doc = docs
        .iter()
        .find(|d| d.class == CLASS_MONO_BEHAVIOUR && !d.stripped && d.body.contains("m_Script:"))?;
    let parsed = parse_doc(doc)?;
    let script = parsed.value.get("m_Script")?;
    if id_of(script.get("fileID")?)? != SCRIPT_FILE_ID {
        return None;
    }
    let script_guid = guid_of(script)?;
    let mapping = parsed.value.as_mapping()?;
    let mut fields = BTreeMap::new();
    let mut kinds = Vec::new();
    for (key, value) in mapping {
        let Some(name) = key
            .as_str()
            .filter(|k| !INTERNAL_FIELDS.contains(k) && *k != "m_Enabled")
        else {
            continue;
        };
        kinds.push((name.to_string(), kind_of(value)));
        fields.insert(name.to_string(), render(value, index));
    }
    let name = fields
        .get("m_Name")
        .filter(|n| !n.is_empty())
        .cloned()
        .unwrap_or_else(|| file_stem_string(Path::new(&asset.path)));
    let broken = index
        .broken_of(at)
        .iter()
        .map(|(_, guid)| format!("broken_ref:{guid}"))
        .collect();
    Some(Loaded {
        row: ScriptableRow {
            path: asset.path.clone(),
            guid: asset.guid.clone(),
            name,
            file_id: parsed.file_id,
            fields,
            anomalies: broken,
        },
        kinds,
        script_guid,
        class_name: parsed
            .value
            .get("m_EditorClassIdentifier")
            .map(text_of)
            .map(|s| class_name(&s))
            .unwrap_or_default(),
    })
}
