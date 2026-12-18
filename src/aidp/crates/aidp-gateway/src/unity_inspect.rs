//! Static inspection of a project's `Assets/`: `GET /api/unity/{health,deps,sprites,audio,prefabs,prefab,anims,anim}`,
//! `animators`, `animator`, `scriptables`, `scriptables/table`, `scenes`,
//! `POST /api/unity/prefab/patch`, `POST /api/unity/scriptable/patch` and
//! `GET /api/unity/file?path=Assets/...`, which serves one media file confined to `Assets/`.

use crate::http::App;
use crate::models::constants::static_ui::CACHE_REVALIDATE;
use crate::models::static_file::StaticFile;
use crate::run_files::{RunFilesReply, MAX_FILE_BYTES};
use crate::unity_routes::resolve_project;
use aidp_unity::inspect::{
    inspect_anim, inspect_animator_with_index, inspect_audio_with_index,
    inspect_dependencies_with_index, inspect_health_with_index, inspect_prefab,
    inspect_scenes_with_index, inspect_scriptable_table_with_index, inspect_sprites_with_index,
    list_animators_with_index, list_anims, list_prefabs, list_scriptable_types_with_index,
    patch_prefab, patch_scriptable, PrefabFieldPatch, PrefabPatchResult, ProjectIndex,
};
use aidp_unity::UnityError;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tiny_http::Method;

const API_PREFIX: &str = "/api";
const UNITY_SEGMENT: &str = "unity";
const QUERY_PROJECT: &str = "project";
const QUERY_PATH: &str = "path";
const QUERY_SCRIPT: &str = "script";
const ASSETS_DIR: &str = "Assets";
const STATUS_OK: u16 = 200;
const STATUS_BAD_REQUEST: u16 = 400;
const STATUS_NOT_FOUND: u16 = 404;
const STATUS_TOO_LARGE: u16 = 413;
const STATUS_INTERNAL: u16 = 500;
const QUERY_REFRESH: &str = "refresh";
const INDEX_TTL: Duration = Duration::from_secs(15);
const NO_FILE: &str = "file not found";
const TOO_LARGE: &str = "file too large";
const MIME_TYPES: [(&str, &str); 7] = [
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("webp", "image/webp"),
    ("wav", "audio/wav"),
    ("ogg", "audio/ogg"),
    ("mp3", "audio/mpeg"),
];
const MIME_AIFF: (&str, &str) = ("aiff", "audio/aiff");

fn mime_of(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    MIME_TYPES
        .iter()
        .chain(std::iter::once(&MIME_AIFF))
        .find(|(e, _)| *e == ext)
        .map(|(_, mime)| *mime)
}

type IndexCache = Mutex<HashMap<PathBuf, (Instant, Arc<ProjectIndex>)>>;

fn index_cache() -> &'static IndexCache {
    static CACHE: OnceLock<IndexCache> = OnceLock::new();
    CACHE.get_or_init(Mutex::default)
}

/// The `ProjectIndex` of `root`, rebuilt when older than 15 s or when `refresh` is set.
pub(crate) fn cached_index(root: &Path, refresh: bool) -> Result<Arc<ProjectIndex>, UnityError> {
    let key = root.to_path_buf();
    let fresh = index_cache()
        .lock()
        .ok()
        .and_then(|cache| cache.get(&key).cloned())
        .filter(|(built, _)| !refresh && built.elapsed() < INDEX_TTL);
    if let Some((_, index)) = fresh {
        return Ok(index);
    }
    let index = Arc::new(ProjectIndex::build(root)?);
    if let Ok(mut cache) = index_cache().lock() {
        cache.insert(key, (Instant::now(), Arc::clone(&index)));
    }
    Ok(index)
}

/// Drops the cached index of `root`, after a change under its `Assets/`.
pub fn invalidate_index(root: &Path) {
    if let Ok(mut cache) = index_cache().lock() {
        cache.remove(root);
    }
}

/// The regular file `rel` (`Assets/...`) names under `project`, `None` when it is not a plain relative
/// path inside `Assets/`, crosses a symbolic link or escapes the folder.
pub(crate) fn resolve_asset(project: &Path, rel: &str) -> Option<PathBuf> {
    if rel.contains('\0') || rel.contains('\\') {
        return None;
    }
    let relative = Path::new(rel);
    let mut parts = relative.components();
    if !matches!(parts.next(), Some(Component::Normal(first)) if first == ASSETS_DIR)
        || !parts.all(|c| matches!(c, Component::Normal(_)))
        || relative.components().count() < 2
    {
        return None;
    }
    let mut current = project.to_path_buf();
    for part in relative.components() {
        current.push(part);
        if std::fs::symlink_metadata(&current)
            .ok()?
            .file_type()
            .is_symlink()
        {
            return None;
        }
    }
    let assets = project.join(ASSETS_DIR).canonicalize().ok()?;
    let resolved = current.canonicalize().ok()?;
    (resolved.starts_with(assets) && resolved.is_file()).then_some(resolved)
}

fn read_asset(project: &Path, rel: &str) -> RunFilesReply {
    let Some(file) = resolve_asset(project, rel) else {
        return RunFilesReply::Error(STATUS_NOT_FOUND, NO_FILE);
    };
    let Some(content_type) = mime_of(&file) else {
        return RunFilesReply::Error(STATUS_NOT_FOUND, NO_FILE);
    };
    match std::fs::metadata(&file) {
        Ok(meta) if meta.len() > MAX_FILE_BYTES => {
            return RunFilesReply::Error(STATUS_TOO_LARGE, TOO_LARGE)
        }
        Ok(_) => {}
        Err(_) => return RunFilesReply::Error(STATUS_NOT_FOUND, NO_FILE),
    }
    match std::fs::read(&file) {
        Ok(bytes) => RunFilesReply::File(StaticFile {
            bytes,
            content_type,
            cache_control: CACHE_REVALIDATE,
            content_encoding: None,
            content_disposition: None,
        }),
        Err(_) => RunFilesReply::Error(STATUS_NOT_FOUND, NO_FILE),
    }
}

fn json_reply<T: Serialize>(result: Result<T, UnityError>) -> RunFilesReply {
    match result {
        Ok(value) => RunFilesReply::Json(STATUS_OK, json!(value)),
        Err(error) => {
            let status = if matches!(error, UnityError::InvalidValue { .. }) {
                STATUS_BAD_REQUEST
            } else {
                STATUS_INTERNAL
            };
            RunFilesReply::Json(status, json!({ "error": error.to_string() }))
        }
    }
}

#[derive(serde::Deserialize)]
struct PatchBody {
    path: String,
    patches: Vec<PrefabFieldPatch>,
    #[serde(default)]
    dry_run: bool,
}

type Patcher = fn(&Path, &str, &[PrefabFieldPatch], bool) -> Result<PrefabPatchResult, UnityError>;

fn patch_reply(root: &Path, body: &Value, patcher: Patcher) -> RunFilesReply {
    let request: PatchBody = match serde_json::from_value(body.clone()) {
        Ok(request) => request,
        Err(error) => {
            return RunFilesReply::Json(STATUS_BAD_REQUEST, json!({ "error": error.to_string() }))
        }
    };
    let result = patcher(root, &request.path, &request.patches, request.dry_run);
    if matches!(&result, Ok(done) if !request.dry_run && done.applied > 0) {
        invalidate_index(root);
    }
    json_reply(result)
}

fn is_inspect_route(segments: &[&str]) -> bool {
    matches!(
        segments,
        [
            UNITY_SEGMENT,
            "health"
                | "deps"
                | "sprites"
                | "audio"
                | "file"
                | "prefabs"
                | "prefab"
                | "anims"
                | "anim"
                | "animators"
                | "animator"
                | "scriptables"
                | "scenes"
        ] | [UNITY_SEGMENT, "prefab" | "scriptable", "patch"]
            | [UNITY_SEGMENT, "scriptables", "table"]
    )
}

/// Answers the inspection routes, `None` for any other request.
pub fn handle(
    app: &App,
    method: &Method,
    path: &str,
    query: &HashMap<String, String>,
    body: &Value,
) -> Option<RunFilesReply> {
    let rest = path
        .strip_prefix(API_PREFIX)
        .unwrap_or(path)
        .trim_matches('/');
    let segments: Vec<&str> = rest.split('/').collect();
    if !is_inspect_route(&segments) {
        return None;
    }
    let is_patch = segments.last() == Some(&"patch");
    if is_patch != (*method == Method::Post) || (!is_patch && *method != Method::Get) {
        return None;
    }
    let requested = query
        .get(QUERY_PROJECT)
        .map(String::as_str)
        .or_else(|| body.get(QUERY_PROJECT).and_then(Value::as_str))
        .filter(|name| !name.is_empty());
    let project = match resolve_project(app, requested) {
        Ok(project) => project,
        Err((status, body)) => return Some(RunFilesReply::Json(status, body)),
    };
    let root = Path::new(project.checkout_path());
    if is_patch {
        let patcher: Patcher = if segments[1] == "scriptable" {
            patch_scriptable
        } else {
            patch_prefab
        };
        return Some(patch_reply(root, body, patcher));
    }
    let asset = query.get(QUERY_PATH).map_or("", String::as_str);
    let refresh = query.contains_key(QUERY_REFRESH);
    let indexed = || cached_index(root, refresh);
    let script = query.get(QUERY_SCRIPT).map_or("", String::as_str);
    if segments.get(2) == Some(&"table") {
        return Some(json_reply(indexed().and_then(|index| {
            inspect_scriptable_table_with_index(root, &index, script)
        })));
    }
    Some(match segments[1] {
        "animators" => json_reply(indexed().map(|index| list_animators_with_index(root, &index))),
        "animator" => {
            json_reply(indexed().and_then(|index| inspect_animator_with_index(root, &index, asset)))
        }
        "scriptables" => {
            json_reply(indexed().map(|index| list_scriptable_types_with_index(root, &index)))
        }
        "scenes" => json_reply(indexed().and_then(|index| inspect_scenes_with_index(root, &index))),
        "health" => json_reply(indexed().map(|index| inspect_health_with_index(root, &index))),
        "sprites" => json_reply(indexed().map(|index| inspect_sprites_with_index(&index))),
        "audio" => json_reply(indexed().map(|index| inspect_audio_with_index(&index))),
        "deps" => {
            json_reply(indexed().and_then(|index| inspect_dependencies_with_index(&index, asset)))
        }
        "prefabs" => json_reply(indexed().map(|index| list_prefabs(root, &index))),
        "prefab" => json_reply(indexed().and_then(|index| inspect_prefab(root, &index, asset))),
        "anims" => json_reply(indexed().map(|index| list_anims(root, &index))),
        "anim" => json_reply(indexed().and_then(|index| inspect_anim(root, &index, asset))),
        _ => read_asset(root, asset),
    })
}

#[cfg(test)]
#[path = "../tests/unit/unity_inspect_tests.rs"]
mod tests;
