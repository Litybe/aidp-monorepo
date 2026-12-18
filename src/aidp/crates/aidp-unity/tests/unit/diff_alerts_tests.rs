use super::*;
use aidp_api_types::{DiffHunk, DiffLine};

const PREFAB: &str = "Assets/A.prefab";
const PREFAB_META: &str = "Assets/A.prefab.meta";
const GUID_ONE: &str = "guid: 0123";
const GUID_TWO: &str = "guid: 4567";
const MARKER_LINE: &str = "<<<<<<< HEAD";
const PLAIN_LINE: &str = "m_Name: A";

fn file(path: &str, status: &str, added: &[&str]) -> DiffFile {
    let lines = added
        .iter()
        .map(|text| DiffLine {
            kind: DiffLineKind::Add,
            old_line: None,
            new_line: Some(1),
            text: (*text).to_string(),
        })
        .collect();
    DiffFile {
        path: path.to_string(),
        previous_path: None,
        status: status.to_string(),
        additions: 0,
        deletions: 0,
        viewed: false,
        binary: false,
        too_large: false,
        hunks: vec![DiffHunk {
            header: String::new(),
            old_start: 0,
            old_count: 0,
            new_start: 1,
            new_count: 1,
            lines,
        }],
    }
}

fn kinds(alerts: &[DiffAlert]) -> Vec<(&str, DiffAlertKind)> {
    alerts.iter().map(|a| (a.path.as_str(), a.kind)).collect()
}

#[test]
fn paired_asset_and_meta_raise_nothing() {
    let files = [
        file(PREFAB, "A", &[PLAIN_LINE]),
        file(PREFAB_META, "A", &[GUID_ONE]),
    ];
    assert!(unity_diff_alerts(&files, true).is_empty());
}

#[test]
fn asset_without_meta_and_meta_without_asset_are_flagged() {
    let missing = [file(PREFAB, "A", &[])];
    assert_eq!(
        kinds(&unity_diff_alerts(&missing, true)),
        [(PREFAB, DiffAlertKind::MissingMeta)]
    );
    let orphan = [file(PREFAB_META, "D", &[])];
    assert_eq!(
        kinds(&unity_diff_alerts(&orphan, true)),
        [(PREFAB_META, DiffAlertKind::OrphanMeta)]
    );
    assert!(unity_diff_alerts(&missing, false).is_empty());
}

#[test]
fn modified_files_and_folder_metas_are_ignored() {
    let files = [
        file(PREFAB, "M", &[]),
        file("Assets/Dir.meta", "A", &[GUID_ONE]),
    ];
    assert!(unity_diff_alerts(&files, true).is_empty());
}

#[test]
fn conflict_marker_in_added_yaml_line_is_flagged() {
    let files = [
        file(PREFAB, "M", &[MARKER_LINE]),
        file("Assets/B.cs", "M", &[MARKER_LINE]),
    ];
    assert_eq!(
        kinds(&unity_diff_alerts(&files, true)),
        [(PREFAB, DiffAlertKind::ConflictMarker)]
    );
}

#[test]
fn duplicate_guid_between_added_metas_is_flagged() {
    let files = [
        file("Assets/A.png.meta", "A", &[GUID_ONE]),
        file("Assets/B.png.meta", "A", &[GUID_ONE]),
        file("Assets/C.png.meta", "A", &[GUID_TWO]),
        file("Assets/A.png", "A", &[]),
        file("Assets/B.png", "A", &[]),
        file("Assets/C.png", "A", &[]),
    ];
    assert_eq!(
        kinds(&unity_diff_alerts(&files, true)),
        [
            ("Assets/A.png.meta", DiffAlertKind::DuplicateGuid),
            ("Assets/B.png.meta", DiffAlertKind::DuplicateGuid)
        ]
    );
}
