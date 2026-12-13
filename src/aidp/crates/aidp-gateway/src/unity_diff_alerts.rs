//! Pure Unity hazard detection over the files of a structured diff.

use crate::models::constants::unity_diff::{
    ADDED_STATUSES, ASSETS_PREFIX, CONFLICT_OURS_MARKER, CONFLICT_THEIRS_MARKER, DELETED_STATUSES,
    GUID_LINE_PREFIX, META_SUFFIX, RENAMED_STATUSES, YAML_EXTENSIONS,
};
use aidp_api_types::{DiffAlert, DiffAlertKind, DiffFile, DiffLineKind};
use std::collections::{BTreeMap, BTreeSet};

fn status_in(file: &DiffFile, set: &[&str]) -> bool {
    set.iter().any(|status| file.status.starts_with(status))
}

fn is_yaml(path: &str) -> bool {
    path.rsplit_once('.')
        .is_some_and(|(_, ext)| YAML_EXTENSIONS.contains(&ext))
}

fn added_lines(file: &DiffFile) -> impl Iterator<Item = &str> {
    file.hunks
        .iter()
        .flat_map(|hunk| &hunk.lines)
        .filter(|line| line.kind == DiffLineKind::Add)
        .map(|line| line.text.as_str())
}

fn has_extension(path: &str) -> bool {
    path.rsplit('/')
        .next()
        .is_some_and(|name| name.contains('.'))
}

/// Flags missing or orphan `.meta`, conflict markers and duplicated GUIDs.
/// `complete` is false when the file list is truncated: pairing checks are then skipped.
pub fn unity_diff_alerts(files: &[DiffFile], complete: bool) -> Vec<DiffAlert> {
    let paths: BTreeSet<&str> = files.iter().map(|file| file.path.as_str()).collect();
    let mut alerts = Vec::new();
    let mut guids: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for file in files {
        let path = file.path.as_str();
        if !path.starts_with(ASSETS_PREFIX) {
            continue;
        }
        let structural = status_in(file, ADDED_STATUSES)
            || status_in(file, DELETED_STATUSES)
            || status_in(file, RENAMED_STATUSES);
        if let Some(asset) = path.strip_suffix(META_SUFFIX) {
            if complete && structural && has_extension(asset) && !paths.contains(asset) {
                alerts.push(alert(path, DiffAlertKind::OrphanMeta));
            }
            if status_in(file, ADDED_STATUSES) {
                if let Some(guid) =
                    added_lines(file).find_map(|text| text.strip_prefix(GUID_LINE_PREFIX))
                {
                    guids.entry(guid.trim()).or_default().push(path);
                }
            }
        } else if complete && structural && !paths.contains(format!("{path}{META_SUFFIX}").as_str())
        {
            alerts.push(alert(path, DiffAlertKind::MissingMeta));
        }
        if is_yaml(path)
            && added_lines(file).any(|text| {
                text.starts_with(CONFLICT_OURS_MARKER) || text.starts_with(CONFLICT_THEIRS_MARKER)
            })
        {
            alerts.push(alert(path, DiffAlertKind::ConflictMarker));
        }
    }
    for duplicated in guids.values().filter(|owners| owners.len() > 1) {
        alerts.extend(
            duplicated
                .iter()
                .map(|path| alert(path, DiffAlertKind::DuplicateGuid)),
        );
    }
    alerts
}

fn alert(path: &str, kind: DiffAlertKind) -> DiffAlert {
    DiffAlert {
        path: path.to_string(),
        kind,
    }
}

#[cfg(test)]
#[path = "../tests/unit/unity_diff_alerts_tests.rs"]
mod tests;
