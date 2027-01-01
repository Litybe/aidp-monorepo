//! Static inspection of a project's `Assets/`: `GET /api/unity/{health,deps,sprites,audio,prefabs,prefab,anims,anim}`,
//! `animators`, `animator`, `scriptables`, `scriptables/table`, `scenes`, `palette`, `build`,
//! `POST /api/unity/profiler/snapshot`,
//! `POST /api/unity/prefab/patch`, `POST /api/unity/scriptable/patch` and
//! `GET /api/unity/file?path=Assets/...`, which serves one media file confined to `Assets/`.

use crate::http::App;
use crate::models::constants::http_status::{
    STATUS_BAD_REQUEST, STATUS_CREATED, STATUS_INTERNAL, STATUS_NOT_FOUND, STATUS_OK,
    STATUS_TOO_LARGE,
};
use crate::models::constants::routes::QUERY_PATH;
use crate::models::constants::routes::QUERY_REFRESH;
use crate::models::constants::static_ui::CACHE_REVALIDATE;
use crate::models::enums::inspect_route::InspectRoute;
use crate::models::enums::ApiStatus;
use crate::models::static_file::StaticFile;
use crate::models::ApiError;
use crate::path_segments::api_segments;
use crate::run_files::{RunFilesReply, MAX_FILE_BYTES};
use crate::unity_routes::resolve_project;
use aidp_gateway_base::models::constants::http_api::NO_FILE;
use aidp_gateway_base::models::constants::http_api::QUERY_PROJECT;
use aidp_gateway_base::models::constants::http_api::TOO_LARGE;
use aidp_unity::assets::{resolve_asset, ASSETS_DIR};
use aidp_unity::inspect::{
    append_profiler_snapshot, inspect_anim, inspect_animator_with_index, inspect_audio_with_index,
    inspect_build_with_index, inspect_dependencies_with_index, inspect_health_with_index,
    inspect_palette_with_index, inspect_prefab, inspect_scenes_with_index,
    inspect_scriptable_table_with_index, inspect_sprites_with_index, list_animators_with_index,
    list_anims, list_prefabs, list_scriptable_types_with_index, load_profiler_snapshots,
    patch_prefab, patch_scriptable, BuildResponse, IndexCache, PaletteOptions, PrefabFieldPatch,
    PrefabPatchResult, ProfilerSnapshot, ProjectIndex,
};
use aidp_unity::UnityError;
use aidp_util::error_kind::{ErrorKind, HasErrorKind};
use aidp_util::file_names::file_safe;
use aidp_util::sync::lock;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tiny_http::Method;

const QUERY_SCRIPT: &str = "script";
const QUERY_PALETTE: &str = "palette";
const QUERY_PALETTE_FILE: &str = "palette_file";
const QUERY_TOLERANCE: &str = "tolerance";
const QUERY_MAX_SPRITES: &str = "max_sprites";
const PROFILER_DIR: &str = "unity-profiler";
const REVALIDATE_AFTER: Duration = Duration::from_secs(1);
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

#[derive(Default)]
struct IndexSlot {
    cache: IndexCache,
    fresh: Option<(Instant, Arc<ProjectIndex>)>,
}

type IndexSlots = Mutex<HashMap<PathBuf, Arc<Mutex<IndexSlot>>>>;

fn index_slot(root: &Path) -> Arc<Mutex<IndexSlot>> {
    static SLOTS: OnceLock<IndexSlots> = OnceLock::new();
    let mut slots = lock(SLOTS.get_or_init(Mutex::default));
    Arc::clone(slots.entry(root.to_path_buf()).or_default())
}

/// The `ProjectIndex` of `root`, checked against the files at most once a second; `refresh` reads
/// every file again. Concurrent requests wait for one build.
pub(crate) fn cached_index(root: &Path, refresh: bool) -> Result<Arc<ProjectIndex>, UnityError> {
    let slot = index_slot(root);
    let mut slot = lock(&slot);
    if refresh {
        *slot = IndexSlot::default();
    }
    if let Some((checked, index)) = &slot.fresh {
        if checked.elapsed() < REVALIDATE_AFTER {
            return Ok(Arc::clone(index));
        }
    }
    let index = slot.cache.load(root)?;
    slot.fresh = Some((Instant::now(), Arc::clone(&index)));
    Ok(index)
}

/// Makes the next request check `root` again, after a change under its `Assets/`.
pub fn invalidate_index(root: &Path) {
    lock(&index_slot(root)).fresh = None;
}

/// Indexes the Unity projects among `roots` and lists their editors, so their first request finds
/// the files already read.
pub(crate) fn warm_indexes(roots: &[PathBuf]) {
    let mut unity = roots
        .iter()
        .filter(|root| root.join(ASSETS_DIR).is_dir())
        .peekable();
    if unity.peek().is_some() {
        crate::unity_routes::warm_processes();
    }
    for root in unity {
        if let Err(error) = cached_index(root, false) {
            tracing::warn!(%error, root = %root.display(), "unity index warm-up failed");
        }
    }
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
            content_security_policy: None,
        }),
        Err(_) => RunFilesReply::Error(STATUS_NOT_FOUND, NO_FILE),
    }
}

fn json_reply<T: Serialize>(result: Result<T, UnityError>) -> RunFilesReply {
    match result {
        Ok(value) => RunFilesReply::Json(STATUS_OK, json!(value)),
        Err(error) => {
            let status = if error.kind() == ErrorKind::Invalid {
                ApiStatus::BadRequest
            } else {
                ApiStatus::Internal
            };
            RunFilesReply::Json(status.status(), ApiError::new(status, error).body())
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
        Err(error) => return bad_request(error.to_string()),
    };
    let result = patcher(root, &request.path, &request.patches, request.dry_run);
    if matches!(&result, Ok(done) if !request.dry_run && done.applied > 0) {
        invalidate_index(root);
    }
    json_reply(result)
}

#[derive(serde::Deserialize)]
struct SnapshotBody {
    #[serde(default)]
    label: String,
    frame_time_ms: f32,
    gc_alloc_kb: f32,
    fps: Option<f32>,
    memory_mb: Option<f32>,
    draw_calls: Option<u32>,
}

fn bad_request(message: String) -> RunFilesReply {
    let (status, body) = ApiError::refused(STATUS_BAD_REQUEST, message);
    RunFilesReply::Json(status, body)
}

fn profiler_file(app: &App, project_id: &str) -> PathBuf {
    let safe = file_safe(project_id, "_.");
    app.state_dir
        .join(PROFILER_DIR)
        .join(format!("{safe}.json"))
}

fn snapshot_reply(file: &Path, body: &Value) -> RunFilesReply {
    let request: SnapshotBody = match serde_json::from_value(body.clone()) {
        Ok(request) => request,
        Err(error) => return bad_request(error.to_string()),
    };
    let valid = |value: f32| value.is_finite() && value >= 0.0;
    if !valid(request.frame_time_ms) || !valid(request.gc_alloc_kb) {
        return bad_request("frame_time_ms and gc_alloc_kb must be >= 0".to_string());
    }
    let snapshot = ProfilerSnapshot {
        timestamp: aidp_util::time::iso_millis(chrono::Utc::now()),
        label: request.label,
        frame_time_ms: request.frame_time_ms,
        gc_alloc_kb: request.gc_alloc_kb,
        fps: request.fps,
        memory_mb: request.memory_mb,
        draw_calls: request.draw_calls,
    };
    match append_profiler_snapshot(file, snapshot.clone()) {
        Ok(()) => RunFilesReply::Json(STATUS_CREATED, json!(snapshot)),
        Err(error) => {
            let (status, body) = ApiError::refused(STATUS_INTERNAL, error);
            RunFilesReply::Json(status, body)
        }
    }
}

fn palette_options(query: &HashMap<String, String>) -> Result<PaletteOptions, UnityError> {
    let mut options = PaletteOptions::from_text(
        query.get(QUERY_PALETTE).map(String::as_str),
        query
            .get(QUERY_PALETTE_FILE)
            .filter(|f| !f.is_empty())
            .cloned(),
    )?;
    if let Some(text) = query.get(QUERY_TOLERANCE) {
        options.tolerance = text.parse().map_err(|_| UnityError::InvalidValue {
            name: QUERY_TOLERANCE,
            value: text.clone(),
        })?;
    }
    if let Some(text) = query.get(QUERY_MAX_SPRITES) {
        options.max_sprites = Some(text.parse().map_err(|_| UnityError::InvalidValue {
            name: QUERY_MAX_SPRITES,
            value: text.clone(),
        })?);
    }
    Ok(options)
}

/// Answers the inspection routes, `None` for any other request.
pub fn handle(
    app: &App,
    method: &Method,
    path: &str,
    query: &HashMap<String, String>,
    body: &Value,
) -> Option<RunFilesReply> {
    let segments = api_segments(path);
    let segments: Vec<&str> = segments.iter().map(String::as_str).collect();
    let route = InspectRoute::parse(&segments)?;
    if route.is_post() != (*method == Method::Post) || (!route.is_post() && *method != Method::Get)
    {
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
    let asset = query.get(QUERY_PATH).map_or("", String::as_str);
    let refresh = query.contains_key(QUERY_REFRESH);
    let indexed = || cached_index(root, refresh);
    let script = query.get(QUERY_SCRIPT).map_or("", String::as_str);
    Some(match route {
        InspectRoute::ProfilerSnapshot => snapshot_reply(&profiler_file(app, &project.id), body),
        InspectRoute::PatchPrefab => patch_reply(root, body, patch_prefab),
        InspectRoute::PatchScriptable => patch_reply(root, body, patch_scriptable),
        InspectRoute::ScriptableTable => json_reply(
            indexed().and_then(|index| inspect_scriptable_table_with_index(root, &index, script)),
        ),
        InspectRoute::Animators => {
            json_reply(indexed().map(|index| list_animators_with_index(root, &index)))
        }
        InspectRoute::Animator => {
            json_reply(indexed().and_then(|index| inspect_animator_with_index(root, &index, asset)))
        }
        InspectRoute::Scriptables => {
            json_reply(indexed().map(|index| list_scriptable_types_with_index(root, &index)))
        }
        InspectRoute::Scenes => {
            json_reply(indexed().and_then(|index| inspect_scenes_with_index(root, &index)))
        }
        InspectRoute::Palette => json_reply(palette_options(query).and_then(|options| {
            indexed().and_then(|i| inspect_palette_with_index(root, &i, &options))
        })),
        InspectRoute::Build => json_reply(indexed().and_then(|index| {
            let report = inspect_build_with_index(root, &index)?;
            let profiler_snapshots = load_profiler_snapshots(&profiler_file(app, &project.id))
                .unwrap_or_else(|error| {
                    tracing::warn!(%error, "profiler history not shown");
                    Vec::new()
                });
            Ok(BuildResponse {
                report,
                profiler_snapshots,
            })
        })),
        InspectRoute::Health => {
            json_reply(indexed().map(|index| inspect_health_with_index(root, &index)))
        }
        InspectRoute::Sprites => {
            json_reply(indexed().map(|index| inspect_sprites_with_index(&index)))
        }
        InspectRoute::Audio => json_reply(indexed().map(|index| inspect_audio_with_index(&index))),
        InspectRoute::Deps => {
            json_reply(indexed().and_then(|index| inspect_dependencies_with_index(&index, asset)))
        }
        InspectRoute::Prefabs => json_reply(indexed().map(|index| list_prefabs(root, &index))),
        InspectRoute::Prefab => {
            json_reply(indexed().and_then(|index| inspect_prefab(root, &index, asset)))
        }
        InspectRoute::Anims => json_reply(indexed().map(|index| list_anims(root, &index))),
        InspectRoute::Anim => {
            json_reply(indexed().and_then(|index| inspect_anim(root, &index, asset)))
        }
        InspectRoute::File => read_asset(root, asset),
    })
}

#[cfg(test)]
#[path = "../tests/unit/unity_inspect_tests.rs"]
mod tests;
