//! P10: build size, static asset footprint and stored profiler snapshots.

use super::health::is_unused_candidate;
use super::ProjectIndex;
use crate::bridge_file::write_atomic;
use crate::UnityError;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::LazyLock;

const VERSION_FILE: &str = "ProjectSettings/ProjectVersion.txt";
const BUILD_SETTINGS_FILE: &str = "ProjectSettings/EditorBuildSettings.asset";
const BUILD_REPORT_FILE: &str = "Library/LastBuild.buildreport";
const YAML_HEADER: &[u8] = b"%YAML";
const MAX_REPORT_BYTES: u64 = 64 * 1024 * 1024;
const TOP_FOLDERS: usize = 15;
const TOP_ASSETS: usize = 30;
const FOLDER_DEPTH: usize = 2;
const MAX_SNAPSHOTS: usize = 100;
const CATEGORY_ORDER: [&str; 10] = [
    "Textures",
    "Audio",
    "Prefabs",
    "Scenes",
    "Animations",
    "Maps",
    "Scripts",
    "Data",
    "Materials",
    "Other",
];

static VERSION_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^m_EditorVersion:\s*(\S+)").unwrap_or_else(|_| unreachable!("static pattern"))
});
static SCENE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^\s*-\s*enabled:\s*(\d)\s*\n\s*path:\s*(.*?)\s*\n\s*guid:\s*([0-9a-f]{32})")
        .unwrap_or_else(|_| unreachable!("static pattern"))
});
static TARGET_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^\s*(?:platform|m_BuildTarget|buildTarget):\s*(\S+)")
        .unwrap_or_else(|_| unreachable!("static pattern"))
});
static SIZE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^\s*(?:totalSize|m_TotalSize):\s*(\d+)")
        .unwrap_or_else(|_| unreachable!("static pattern"))
});
static TIME_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^\s*(?:totalTimeSeconds|totalTime|m_TotalTimeSeconds):\s*([0-9.]+)")
        .unwrap_or_else(|_| unreachable!("static pattern"))
});

/// One scene of the Editor build settings.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct BuildSceneEntry {
    pub path: String,
    pub enabled: bool,
    pub guid: String,
}

/// What a readable (YAML) `LastBuild.buildreport` says.
#[derive(Debug, Clone, Default, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct LastBuildSummary {
    pub build_target: Option<String>,
    pub total_size_bytes: Option<u64>,
    pub total_time_sec: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct CategoryWeight {
    pub category: String,
    pub count: usize,
    pub bytes: u64,
    pub share_pct: f64,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct FolderWeight {
    pub path: String,
    pub count: usize,
    pub bytes: u64,
    pub share_pct: f64,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct HeavyAsset {
    pub path: String,
    pub guid: String,
    pub category: String,
    pub size_bytes: u64,
    pub is_unused: bool,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct BuildReport {
    pub unity_version: Option<String>,
    pub build_scenes: Vec<BuildSceneEntry>,
    pub has_build_report: bool,
    pub build_report_size_bytes: Option<u64>,
    pub last_build: Option<LastBuildSummary>,
    pub total_assets: usize,
    pub total_bytes: u64,
    pub unused_assets: usize,
    pub unused_bytes: u64,
    pub categories: Vec<CategoryWeight>,
    pub top_folders: Vec<FolderWeight>,
    pub top_assets: Vec<HeavyAsset>,
}

/// Answer of `GET /api/unity/build`.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct BuildResponse {
    pub report: BuildReport,
    pub profiler_snapshots: Vec<ProfilerSnapshot>,
}

/// One manual or MCP profiler reading, stored in the daemon state dir.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ProfilerSnapshot {
    pub timestamp: String,
    pub label: String,
    pub frame_time_ms: f32,
    pub gc_alloc_kb: f32,
    #[serde(default)]
    pub fps: Option<f32>,
    #[serde(default)]
    pub memory_mb: Option<f32>,
    #[serde(default)]
    pub draw_calls: Option<u32>,
}

/// The stored snapshots of `path`, empty when the file is absent.
pub fn load_profiler_snapshots(path: &Path) -> Result<Vec<ProfilerSnapshot>, UnityError> {
    let unreadable = |reason: String| UnityError::Unreadable {
        path: path.to_path_buf(),
        reason,
    };
    let text = match aidp_core::text::read_text_lenient(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(unreadable(error.to_string())),
    };
    serde_json::from_str(&text).map_err(|error| unreadable(error.to_string()))
}

/// Appends `snapshot` to the file, keeping the newest 100, written atomically.
pub fn append_profiler_snapshot(path: &Path, snapshot: ProfilerSnapshot) -> Result<(), UnityError> {
    let mut all = load_profiler_snapshots(path)?;
    all.push(snapshot);
    let excess = all.len().saturating_sub(MAX_SNAPSHOTS);
    all.drain(..excess);
    write_atomic(path, &serde_json::to_string_pretty(&all)?)?;
    Ok(())
}

fn category_of(ext: &str) -> &'static str {
    match ext {
        "png" | "jpg" | "jpeg" | "tga" | "webp" | "psd" | "gif" | "bmp" | "exr" | "tif"
        | "tiff" | "spriteatlas" => "Textures",
        "wav" | "ogg" | "mp3" | "aiff" | "aif" | "flac" | "mixer" => "Audio",
        "prefab" => "Prefabs",
        "unity" => "Scenes",
        "anim" | "controller" | "overridecontroller" | "playable" => "Animations",
        "ldtk" | "tmx" | "tsx" => "Maps",
        "cs" | "dll" | "asmdef" | "asmref" => "Scripts",
        "asset" | "json" | "txt" | "csv" | "xml" | "bytes" | "yaml" | "yml" => "Data",
        "mat" | "shader" | "shadergraph" | "cginc" | "hlsl" => "Materials",
        _ => "Other",
    }
}

fn pct(part: u64, total: u64) -> f64 {
    if total == 0 {
        0.0
    } else {
        (part as f64 / total as f64 * 1000.0).round() / 10.0
    }
}

fn folder_of(path: &str) -> String {
    let parts: Vec<&str> = path.split('/').collect();
    let depth = (parts.len() - 1).min(1 + FOLDER_DEPTH);
    parts[..depth.max(1)].join("/")
}

fn read_text(root: &Path, rel: &str) -> Option<String> {
    aidp_core::text::read_text_lenient(root.join(rel)).ok()
}

fn build_scenes(root: &Path) -> Vec<BuildSceneEntry> {
    let Some(text) = read_text(root, BUILD_SETTINGS_FILE) else {
        return Vec::new();
    };
    let text = text.replace("\r\n", "\n");
    SCENE_RE
        .captures_iter(&text)
        .map(|c| BuildSceneEntry {
            path: c[2].to_string(),
            enabled: &c[1] == "1",
            guid: c[3].to_string(),
        })
        .collect()
}

fn last_build(root: &Path) -> (bool, Option<u64>, Option<LastBuildSummary>) {
    let file = root.join(BUILD_REPORT_FILE);
    let Ok(meta) = std::fs::metadata(&file) else {
        return (false, None, None);
    };
    let size = meta.len();
    let summary = (size <= MAX_REPORT_BYTES)
        .then(|| std::fs::read(&file).ok())
        .flatten()
        .filter(|bytes| bytes.starts_with(YAML_HEADER))
        .map(|bytes| {
            let text = String::from_utf8_lossy(&bytes);
            LastBuildSummary {
                build_target: TARGET_RE.captures(&text).map(|c| c[1].to_string()),
                total_size_bytes: SIZE_RE.captures(&text).and_then(|c| c[1].parse().ok()),
                total_time_sec: TIME_RE.captures(&text).and_then(|c| c[1].parse().ok()),
            }
        });
    (true, Some(size), summary)
}

pub fn inspect_build(root: &Path) -> Result<BuildReport, UnityError> {
    inspect_build_with_index(root, &ProjectIndex::build(root)?)
}

pub fn inspect_build_with_index(
    root: &Path,
    index: &ProjectIndex,
) -> Result<BuildReport, UnityError> {
    let (has_build_report, build_report_size_bytes, last_build) = last_build(root);
    let files: Vec<usize> = (0..index.assets.len())
        .filter(|&i| !index.assets[i].is_dir)
        .collect();
    let total_bytes: u64 = files.iter().map(|&i| index.assets[i].size).sum();
    let unused = |i: usize| {
        let asset = &index.assets[i];
        index.referenced_by[i].is_empty() && is_unused_candidate(&asset.path, &asset.extension())
    };
    let unused_list: Vec<usize> = files.iter().copied().filter(|&i| unused(i)).collect();
    let mut by_category: HashMap<&str, (usize, u64)> = HashMap::new();
    let mut by_folder: BTreeMap<String, (usize, u64)> = BTreeMap::new();
    for &i in &files {
        let asset = &index.assets[i];
        let entry = by_category
            .entry(category_of(&asset.extension()))
            .or_default();
        entry.0 += 1;
        entry.1 += asset.size;
        let entry = by_folder.entry(folder_of(&asset.path)).or_default();
        entry.0 += 1;
        entry.1 += asset.size;
    }
    let categories = CATEGORY_ORDER
        .iter()
        .map(|&name| {
            let (count, bytes) = by_category.get(name).copied().unwrap_or_default();
            CategoryWeight {
                category: name.to_string(),
                count,
                bytes,
                share_pct: pct(bytes, total_bytes),
            }
        })
        .collect();
    let mut top_folders: Vec<FolderWeight> = by_folder
        .into_iter()
        .map(|(path, (count, bytes))| FolderWeight {
            path,
            count,
            bytes,
            share_pct: pct(bytes, total_bytes),
        })
        .collect();
    top_folders.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.path.cmp(&b.path)));
    top_folders.truncate(TOP_FOLDERS);
    let mut heavy = files.clone();
    heavy.sort_by(|&a, &b| {
        index.assets[b]
            .size
            .cmp(&index.assets[a].size)
            .then_with(|| index.assets[a].path.cmp(&index.assets[b].path))
    });
    let top_assets = heavy
        .into_iter()
        .take(TOP_ASSETS)
        .map(|i| {
            let asset = &index.assets[i];
            HeavyAsset {
                path: asset.path.clone(),
                guid: asset.guid.clone(),
                category: category_of(&asset.extension()).to_string(),
                size_bytes: asset.size,
                is_unused: unused(i),
            }
        })
        .collect();
    Ok(BuildReport {
        unity_version: read_text(root, VERSION_FILE)
            .and_then(|t| VERSION_RE.captures(&t).map(|c| c[1].to_string())),
        build_scenes: build_scenes(root),
        has_build_report,
        build_report_size_bytes,
        last_build,
        total_assets: files.len(),
        total_bytes,
        unused_assets: unused_list.len(),
        unused_bytes: unused_list.iter().map(|&i| index.assets[i].size).sum(),
        categories,
        top_folders,
        top_assets,
    })
}
