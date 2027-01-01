use super::kinds::ScriptableColumnKind;
use super::prefab_patch::{patch_file, PrefabFieldPatch, PrefabPatchResult};
use super::units::{
    guid_of, id_of, invalid, parse_doc, read_yaml_asset, split_docs, text_of, CLASS_MONO_BEHAVIOUR,
    INTERNAL_FIELDS,
};
use super::{ProjectIndex, UnityError};
use aidp_core::cost::anomaly::median_of;
use aidp_util::paths::file_stem_string;
use rayon::prelude::*;
use serde::Serialize;
use serde_yaml::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

const ASSET_EXT: &str = ".asset";
const SCRIPT_FILE_ID: &str = "11500000";
const SCRIPT_EXT: &str = "cs";
const MAX_ASSET_BYTES: u64 = 8 * 1024 * 1024;
const MIN_ROWS_FOR_OUTLIER: usize = 4;
const OUTLIER_FACTOR: f64 = 3.0;
const ID_FIELDS: [&str; 3] = ["_id", "id", "m_Name"];

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ScriptableTypeSummary {
    pub script_guid: String,
    pub script_name: String,
    pub script_path: Option<String>,
    pub count: usize,
    pub folders: Vec<String>,
    pub anomaly_count: usize,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ScriptableColumn {
    pub name: String,
    pub kind: ScriptableColumnKind,
    pub editable: bool,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ScriptableRow {
    pub path: String,
    pub guid: String,
    pub name: String,
    pub file_id: String,
    pub fields: BTreeMap<String, String>,
    pub anomalies: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ScriptableTable {
    pub script_guid: String,
    pub script_name: String,
    pub script_path: Option<String>,
    pub columns: Vec<ScriptableColumn>,
    pub rows: Vec<ScriptableRow>,
}

struct Loaded {
    row: ScriptableRow,
    kinds: Vec<(String, ScriptableColumnKind)>,
    script_guid: String,
    class_name: String,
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

fn load_asset(root: &Path, index: &ProjectIndex, at: usize) -> Option<Loaded> {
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

fn detect_anomalies(rows: &mut [ScriptableRow], columns: &[ScriptableColumn]) {
    let kind_of_column: HashMap<&str, ScriptableColumnKind> =
        columns.iter().map(|c| (c.name.as_str(), c.kind)).collect();
    for key in ID_FIELDS {
        let mut seen: HashMap<String, usize> = HashMap::new();
        for row in rows.iter() {
            if let Some(value) = row.fields.get(key).filter(|v| !v.is_empty()) {
                *seen.entry(value.clone()).or_default() += 1;
            }
        }
        for row in rows.iter_mut() {
            match row.fields.get(key) {
                Some(value) if !value.is_empty() && seen.get(value).copied().unwrap_or(0) > 1 => {
                    row.anomalies.push(format!("duplicate_id:{key}={value}"));
                }
                Some(value)
                    if value.is_empty()
                        && kind_of_column.get(key) == Some(&ScriptableColumnKind::String) =>
                {
                    row.anomalies.push(format!("empty_key:{key}"));
                }
                _ => {}
            }
        }
    }
    if rows.len() < MIN_ROWS_FOR_OUTLIER {
        return;
    }
    for column in columns
        .iter()
        .filter(|c| c.kind == ScriptableColumnKind::Number)
    {
        let parsed: Vec<Option<f64>> = rows
            .iter()
            .map(|r| r.fields.get(&column.name)?.parse().ok())
            .collect();
        let mut values: Vec<f64> = parsed.iter().flatten().copied().collect();
        if values.len() < MIN_ROWS_FOR_OUTLIER {
            continue;
        }
        let limit = median_of(&mut values) * OUTLIER_FACTOR;
        for (row, value) in rows.iter_mut().zip(parsed) {
            if let Some(v) = value.filter(|v| limit > 0.0 && *v > limit) {
                row.anomalies.push(format!("outlier:{}={v}", column.name));
            }
        }
    }
}

fn columns_of(group: &[Loaded]) -> Vec<ScriptableColumn> {
    let mut order: Vec<String> = Vec::new();
    let mut kinds: HashMap<String, BTreeSet<ScriptableColumnKind>> = HashMap::new();
    for loaded in group {
        for (name, kind) in &loaded.kinds {
            if !kinds.contains_key(name) {
                order.push(name.clone());
            }
            kinds.entry(name.clone()).or_default().insert(*kind);
        }
    }
    order
        .into_iter()
        .map(|name| {
            let seen = &kinds[&name];
            let kind = if seen.len() == 1 {
                seen.iter()
                    .next()
                    .copied()
                    .unwrap_or(ScriptableColumnKind::String)
            } else {
                ScriptableColumnKind::String
            };
            ScriptableColumn {
                editable: matches!(
                    kind,
                    ScriptableColumnKind::String
                        | ScriptableColumnKind::Number
                        | ScriptableColumnKind::Bool
                ),
                kind,
                name,
            }
        })
        .collect()
}

/// False when `assets[at]` points to C# scripts, none of them among the queried `scripts`.
/// Always true without a queried script: a package script is not in the index.
pub(super) fn may_hold(index: &ProjectIndex, at: usize, scripts: &[usize]) -> bool {
    let references = &index.references[at];
    scripts.is_empty()
        || scripts.iter().any(|s| references.contains(s))
        || references
            .iter()
            .all(|&i| index.assets[i].extension() != SCRIPT_EXT)
}

/// The project scripts `query` names, by GUID or case-insensitive file stem.
pub(super) fn scripts_named(index: &ProjectIndex, query: &str) -> Vec<usize> {
    (0..index.assets.len())
        .filter(|&i| {
            let a = &index.assets[i];
            a.extension() == SCRIPT_EXT
                && (a.guid == query
                    || file_stem_string(Path::new(&a.path)).eq_ignore_ascii_case(query))
        })
        .collect()
}

fn groups(
    root: &Path,
    index: &ProjectIndex,
    wanted: impl Fn(usize) -> bool + Sync,
) -> Vec<ScriptableTable> {
    let mut by_script: BTreeMap<String, Vec<Loaded>> = BTreeMap::new();
    let all: Vec<Loaded> = (0..index.assets.len())
        .into_par_iter()
        .filter(|&at| wanted(at))
        .filter_map(|at| load_asset(root, index, at))
        .collect();
    for loaded in all {
        by_script
            .entry(loaded.script_guid.clone())
            .or_default()
            .push(loaded);
    }
    by_script
        .into_iter()
        .map(|(script_guid, mut loaded)| {
            loaded.sort_by(|a, b| a.row.path.cmp(&b.row.path));
            let script_path = index
                .find_guid(&script_guid)
                .map(|i| index.assets[i].path.clone());
            let script_name = script_path
                .as_deref()
                .and_then(|p| Path::new(p).file_stem())
                .map(|s| s.to_string_lossy().into_owned())
                .or_else(|| {
                    loaded
                        .iter()
                        .map(|l| l.class_name.clone())
                        .find(|n| !n.is_empty())
                })
                .unwrap_or_else(|| script_guid.clone());
            let columns = columns_of(&loaded);
            let mut rows: Vec<ScriptableRow> = loaded.into_iter().map(|l| l.row).collect();
            detect_anomalies(&mut rows, &columns);
            ScriptableTable {
                script_guid,
                script_name,
                script_path,
                columns,
                rows,
            }
        })
        .collect()
}

fn folder(path: &str) -> String {
    path.rsplit_once('/')
        .map_or(String::new(), |(dir, _)| dir.to_string())
}

/// `.asset` MonoBehaviours grouped by script.
pub fn list_scriptable_types_with_index(
    root: &Path,
    index: &ProjectIndex,
) -> Vec<ScriptableTypeSummary> {
    groups(root, index, |_| true)
        .into_iter()
        .map(|g| ScriptableTypeSummary {
            count: g.rows.len(),
            folders: g
                .rows
                .iter()
                .map(|r| folder(&r.path))
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect(),
            anomaly_count: g.rows.iter().map(|r| r.anomalies.len()).sum(),
            script_guid: g.script_guid,
            script_name: g.script_name,
            script_path: g.script_path,
        })
        .collect()
}

/// The rows and columns of the ScriptableObject type `script_query` (script GUID or case-insensitive name).
pub fn inspect_scriptable_table_with_index(
    root: &Path,
    index: &ProjectIndex,
    script_query: &str,
) -> Result<ScriptableTable, UnityError> {
    let scripts = scripts_named(index, script_query);
    groups(root, index, |at| may_hold(index, at, &scripts))
        .into_iter()
        .find(|g| g.script_guid == script_query || g.script_name.eq_ignore_ascii_case(script_query))
        .ok_or_else(|| invalid("script", script_query))
}

/// Surgical line patch of the `.asset` `rel_path`, same rules as `patch_prefab`.
pub fn patch_scriptable(
    root: &Path,
    rel_path: &str,
    patches: &[PrefabFieldPatch],
    dry_run: bool,
) -> Result<PrefabPatchResult, UnityError> {
    patch_file(root, rel_path, ASSET_EXT, patches, dry_run)
}
