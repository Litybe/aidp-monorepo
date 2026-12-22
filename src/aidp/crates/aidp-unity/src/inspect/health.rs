//! P6: project health (missing scripts, broken GUIDs, import settings, unused assets) and GUID dependencies.

use super::{audio::audio_warnings, sprites::pixel_art_warning, ProjectIndex};
use crate::UnityError;
use serde::Serialize;
use std::path::Path;

/// Most `unused_asset` issues returned; `unused_total` keeps the real count.
const MAX_UNUSED: usize = 200;
const TEXTURE_EXTS: [&str; 5] = ["png", "jpg", "jpeg", "tga", "webp"];
const AUDIO_EXTS: [&str; 4] = ["wav", "ogg", "mp3", "aiff"];
const UNUSED_EXTS: [&str; 2] = ["prefab", "mat"];
const UNUSED_EXCLUDED_PREFIXES: [&str; 3] = [
    "Assets/Resources/",
    "Assets/StreamingAssets/",
    "Assets/Editor/",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(rename = "IssueSeverity"))]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Error,
    Warning,
    Info,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum IssueKind {
    MissingScript,
    BrokenGuid,
    PixelArtImport,
    AudioImport,
    UnusedAsset,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct HealthIssue {
    pub kind: IssueKind,
    pub severity: Severity,
    pub path: String,
    pub guid: Option<String>,
    pub message: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Default, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct HealthSummary {
    pub errors: usize,
    pub warnings: usize,
    pub infos: usize,
    pub unused_total: usize,
    pub unused_bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct UnityHealthReport {
    pub project_root: String,
    pub summary: HealthSummary,
    pub issues: Vec<HealthIssue>,
    pub total_assets: usize,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct UnityAssetDeps {
    pub asset_path: String,
    pub guid: String,
    pub references: Vec<String>,
    pub referenced_by: Vec<String>,
}

pub(super) fn is_unused_candidate(path: &str, ext: &str) -> bool {
    !UNUSED_EXCLUDED_PREFIXES.iter().any(|p| path.starts_with(p))
        && [&TEXTURE_EXTS[..], &AUDIO_EXTS[..], &UNUSED_EXTS[..]]
            .iter()
            .any(|exts| exts.contains(&ext))
}

pub fn inspect_health(project_root: &Path) -> Result<UnityHealthReport, UnityError> {
    let index = ProjectIndex::build(project_root)?;
    Ok(inspect_health_with_index(project_root, &index))
}

pub fn inspect_health_with_index(project_root: &Path, index: &ProjectIndex) -> UnityHealthReport {
    let mut issues = Vec::new();
    let mut push = |kind, severity, i: usize, message: String| {
        let asset = &index.assets[i];
        issues.push(HealthIssue {
            kind,
            severity,
            path: asset.path.clone(),
            guid: Some(asset.guid.clone()),
            message,
            size_bytes: asset.size,
        });
    };
    for &i in &index.missing_scripts {
        push(
            IssueKind::MissingScript,
            Severity::Error,
            i,
            "missing script (m_Script: {fileID: 0})".to_string(),
        );
    }
    for (i, guid) in &index.broken {
        push(
            IssueKind::BrokenGuid,
            Severity::Error,
            *i,
            format!("guid {guid} not found in the project"),
        );
    }
    for (i, asset) in index.assets.iter().enumerate() {
        if let Some(message) = asset.texture.as_ref().and_then(pixel_art_warning) {
            push(IssueKind::PixelArtImport, Severity::Warning, i, message);
        }
        for message in audio_warnings(asset) {
            push(IssueKind::AudioImport, Severity::Warning, i, message);
        }
    }
    let mut unused: Vec<usize> = (0..index.assets.len())
        .filter(|&i| {
            let asset = &index.assets[i];
            !asset.is_dir
                && index.referenced_by[i].is_empty()
                && is_unused_candidate(&asset.path, &asset.extension())
        })
        .collect();
    unused.sort_by(|&a, &b| index.assets[b].size.cmp(&index.assets[a].size));
    let unused_total = unused.len();
    let unused_bytes = unused.iter().map(|&i| index.assets[i].size).sum();
    for &i in unused.iter().take(MAX_UNUSED) {
        push(
            IssueKind::UnusedAsset,
            Severity::Info,
            i,
            "no incoming reference".to_string(),
        );
    }
    let count = |s: Severity| issues.iter().filter(|x| x.severity == s).count();
    let summary = HealthSummary {
        errors: count(Severity::Error),
        warnings: count(Severity::Warning),
        infos: count(Severity::Info),
        unused_total,
        unused_bytes,
    };
    UnityHealthReport {
        project_root: project_root.to_string_lossy().into_owned(),
        summary,
        issues,
        total_assets: index.assets.iter().filter(|a| !a.is_dir).count(),
    }
}

pub fn inspect_dependencies(
    project_root: &Path,
    asset_path: &str,
) -> Result<UnityAssetDeps, UnityError> {
    inspect_dependencies_with_index(&ProjectIndex::build(project_root)?, asset_path)
}

pub fn inspect_dependencies_with_index(
    index: &ProjectIndex,
    asset_path: &str,
) -> Result<UnityAssetDeps, UnityError> {
    let i = index
        .find_path(asset_path)
        .ok_or_else(|| UnityError::InvalidValue {
            name: "asset path",
            value: asset_path.to_string(),
        })?;
    let paths = |set: &std::collections::BTreeSet<usize>| {
        set.iter().map(|&j| index.assets[j].path.clone()).collect()
    };
    Ok(UnityAssetDeps {
        asset_path: index.assets[i].path.clone(),
        guid: index.assets[i].guid.clone(),
        references: paths(&index.references[i]),
        referenced_by: paths(&index.referenced_by[i]),
    })
}
