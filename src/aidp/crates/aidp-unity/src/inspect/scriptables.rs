use super::models::scriptable_row::ScriptableRow;
use super::models::scriptable_table::ScriptableTable;
use super::models::scriptable_type_summary::ScriptableTypeSummary;
use super::prefab_patch::{patch_file, PrefabFieldPatch, PrefabPatchResult};
use super::scriptable_analysis::{columns_of, detect_anomalies};
use super::scriptable_load::{load_asset, Loaded, ASSET_EXT};
use super::units::invalid;
use super::ProjectIndex;
use crate::error::UnityError;
use aidp_util::paths::file_stem_string;
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const SCRIPT_EXT: &str = "cs";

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
