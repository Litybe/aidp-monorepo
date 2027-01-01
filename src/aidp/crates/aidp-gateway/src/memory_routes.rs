//! `/api/memory` and `/api/rag`: the project memory and the RAG search over HTTP.
//!
//! Writes are refused in read-only mode by the central guard of `http.rs`.

use crate::app_state::App;
use crate::lenient_body::lenient_body;
use crate::memory_ingest::{Enqueued, MemoryHub, ReindexJob};
use crate::models::constants::code_graph_routes::{GRAPH_SEGMENT, IMPORT_SCIP_SEGMENT};
use crate::models::constants::routes::MEMORY_SEGMENT;
use crate::models::enums::reindex_trigger::ReindexTrigger;
use crate::models::import_scip_request::ImportScipRequest;
use crate::models::memory_merge_request::MemoryMergeRequest;
use crate::models::reindex_request::ReindexRequest;
use crate::request_project::resolve_project;
use aidp_gateway_base::models::api_error::ApiError;
use aidp_gateway_base::models::api_error::Reply;
use aidp_gateway_base::models::constants::http_api::QUERY_LIMIT;
use aidp_gateway_base::models::constants::http_api::QUERY_PROJECT;
use aidp_gateway_base::models::constants::http_status::{
    STATUS_ACCEPTED, STATUS_BAD_REQUEST, STATUS_CONFLICT, STATUS_CREATED, STATUS_INTERNAL,
    STATUS_NOT_FOUND, STATUS_OK,
};
use aidp_gateway_base::models::enums::api_status::ApiStatus;
use aidp_gateway_base::path_segments::api_segments;
use aidp_gateway_base::query_params::{flag_param, number_param};
use aidp_gateway_base::request_body::parse_body;
use aidp_memory::agent_roles::parse_domains;
use aidp_memory::code_graph;
use aidp_memory::models::constants::code_graph::{DEFAULT_DEPTH, DEFAULT_LIMIT};
use aidp_memory::models::constants::limits::DEFAULT_K;
use aidp_memory::models::constants::limits::DEFAULT_SEARCH_BUDGET;
use aidp_memory::models::hit_view::HitView;
use aidp_memory::models::memory_filter::MemoryFilter;
use aidp_memory::models::memory_patch::MemoryPatch;
use aidp_memory::models::memory_ref::MemoryRef;
use aidp_memory::models::memory_scope::MemoryScope;
use aidp_memory::{
    error::MemoryError,
    manager::MemoryManager,
    models::{
        enums::{
            graph_action::GraphAction, memory_kind::MemoryKind, memory_status::MemoryStatus,
            route::Route, source::Source,
        },
        graph_query::GraphQuery,
        memory::Memory,
        new_memory::NewMemory,
        project_ref::ProjectRef,
        search_query::SearchQuery,
    },
    pack::pack,
};
use aidp_util::error_kind::HasErrorKind;
use aidp_util::text::comma_list;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Component, Path};
use tiny_http::Method;

const RAG_SEGMENT: &str = "rag";
const NO_SCIP_INDEX: &str = "SCIP index not found";
const OUTSIDE_PROJECT: &str = "`path` must be a relative path inside the project folder";

fn memory_failure(error: MemoryError) -> Reply {
    let code = match &error {
        MemoryError::Json(_) => STATUS_BAD_REQUEST,
        other => ApiStatus::from(other.kind()).status(),
    };
    ApiError::refused(code, error)
}

/// Body of `POST /api/memory`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CreateBody {
    kind: MemoryKind,
    title: String,
    text: String,
    #[serde(default)]
    scope: MemoryScope,
    #[serde(default)]
    refs: Vec<MemoryRef>,
    #[serde(default)]
    confidence: Option<f64>,
    #[serde(default)]
    status: Option<MemoryStatus>,
    #[serde(default)]
    supersedes: Option<String>,
}

/// Body of `PATCH /api/memory/:id`; `scope` fields may also sit at the top level.
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct PatchBody {
    kind: Option<MemoryKind>,
    title: Option<String>,
    text: Option<String>,
    confidence: Option<f64>,
    route: Option<Route>,
    paths: Option<Vec<String>>,
    tags: Option<Vec<String>>,
    scope: Option<PatchScope>,
}

#[derive(Deserialize, Default)]
struct PatchScope {
    route: Option<Route>,
    paths: Option<Vec<String>>,
    tags: Option<Vec<String>>,
}

impl From<PatchBody> for MemoryPatch {
    fn from(body: PatchBody) -> Self {
        let scope = body.scope.unwrap_or_default();
        MemoryPatch {
            kind: body.kind,
            title: body.title,
            text: body.text,
            route: scope.route.or(body.route),
            paths: scope.paths.or(body.paths),
            tags: scope.tags.or(body.tags),
            confidence: body.confidence,
        }
    }
}

fn parse_filter(query: &HashMap<String, String>) -> Result<MemoryFilter, Reply> {
    let non_empty = |name: &str| {
        query
            .get(name)
            .map(String::as_str)
            .filter(|v| !v.is_empty())
    };
    Ok(MemoryFilter {
        status: non_empty("status")
            .map(MemoryStatus::parse)
            .transpose()
            .map_err(memory_failure)?,
        kind: non_empty("kind")
            .map(MemoryKind::parse)
            .transpose()
            .map_err(memory_failure)?,
        query: non_empty("q").map(str::to_string),
    })
}

/// Everything a handler needs: the hub, the manager's store and the project.
struct Scope {
    hub: std::sync::Arc<MemoryHub>,
    store: std::sync::Arc<aidp_memory::store::MemoryStore>,
    project: ProjectRef,
}

fn scope(app: &App, requested: Option<&str>) -> Result<Scope, Reply> {
    let project = resolve_project(app, requested)?;
    let store = app.memory.store().map_err(memory_failure)?;
    Ok(Scope {
        hub: app.memory.clone(),
        store,
        project: MemoryHub::project_ref(&project),
    })
}

fn memory_json(memory: &Memory) -> Value {
    serde_json::to_value(memory).unwrap_or(Value::Null)
}

fn list(scope: &Scope, query: &HashMap<String, String>) -> Reply {
    let filter = match parse_filter(query) {
        Ok(filter) => filter,
        Err(reply) => return reply,
    };
    match MemoryManager::new(&scope.store).list(&scope.project.key, &filter) {
        Ok(memories) => (
            STATUS_OK,
            Value::Array(memories.iter().map(memory_json).collect()),
        ),
        Err(error) => memory_failure(error),
    }
}

fn create(scope: &Scope, body: &Value) -> Reply {
    let parsed: CreateBody = match parse_body(body.clone()) {
        Ok(parsed) => parsed,
        Err(error) => return error.reply(),
    };
    let mut new = NewMemory::proposal(
        scope.project.key.clone(),
        parsed.kind,
        parsed.title,
        parsed.text,
    );
    new.scope = parsed.scope;
    new.refs = parsed.refs;
    new.supersedes = parsed.supersedes;
    if let Some(confidence) = parsed.confidence {
        new.confidence = confidence;
    }
    if let Some(status) = parsed.status {
        new.status = status;
    }
    match MemoryManager::new(&scope.store).add(new) {
        Ok(outcome) => {
            scope.hub.sync_notes(&scope.project);
            if outcome.memory.status == MemoryStatus::Proposed && !outcome.deduplicated {
                scope.hub.emit_proposed(&outcome.memory);
            } else {
                scope.hub.emit_changed(&outcome.memory, "added");
            }
            let code = if outcome.deduplicated {
                STATUS_OK
            } else {
                STATUS_CREATED
            };
            (
                code,
                json!({
                    "memory": memory_json(&outcome.memory),
                    "deduplicated": outcome.deduplicated,
                    "activated": outcome.activated,
                }),
            )
        }
        Err(error) => memory_failure(error),
    }
}

fn changed(scope: &Scope, action: &str, result: aidp_memory::error::Result<Memory>) -> Reply {
    match result {
        Ok(memory) => {
            scope.hub.sync_notes(&scope.project);
            scope.hub.emit_changed(&memory, action);
            (STATUS_OK, memory_json(&memory))
        }
        Err(error) => memory_failure(error),
    }
}

fn memory_route(
    scope: &Scope,
    method: &Method,
    rest: &[&str],
    query: &HashMap<String, String>,
    body: &Value,
) -> Option<Reply> {
    let manager = MemoryManager::new(&scope.store);
    let project = scope.project.key.as_str();
    Some(match (method, rest) {
        (Method::Get, []) => list(scope, query),
        (Method::Post, []) => create(scope, body),
        (Method::Get, [id]) => match manager.get(project, id) {
            Ok(memory) => (STATUS_OK, memory_json(&memory)),
            Err(error) => memory_failure(error),
        },
        (Method::Patch, [id]) => {
            let patch: PatchBody = match parse_body(body.clone()) {
                Ok(parsed) => parsed,
                Err(error) => return Some(error.reply()),
            };
            changed(scope, "edited", manager.edit(project, id, &patch.into()))
        }
        (Method::Post, [id, "approve"]) => changed(scope, "approved", manager.approve(project, id)),
        (Method::Post, [id, "archive"]) => changed(scope, "archived", manager.archive(project, id)),
        (Method::Post, [id, "merge"]) => match lenient_body::<MemoryMergeRequest>(body).into {
            Some(into) => changed(scope, "merged", manager.merge(project, id, &into)),
            None => ApiError::refused(
                STATUS_BAD_REQUEST,
                "`into` (the target memory id) is required",
            ),
        },
        _ => return None,
    })
}

fn search(scope: &Scope, query: &HashMap<String, String>) -> Reply {
    let text = query.get("q").map(String::as_str).unwrap_or_default();
    if text.trim().is_empty() {
        return ApiError::refused(STATUS_BAD_REQUEST, "`q` (the search text) is required");
    }
    let mut request = SearchQuery::new(scope.project.key.clone(), text);
    request.k = number_param(query, "k", DEFAULT_K);
    request.path_glob = query.get("path").filter(|v| !v.is_empty()).cloned();
    if let Some(raw) = query.get("source").filter(|v| !v.is_empty()) {
        match Source::parse_list(raw) {
            Ok(sources) => request.sources = sources,
            Err(error) => return memory_failure(error),
        }
    }
    let agent_type = query
        .get("agentType")
        .map(|agent| agent.trim().to_string())
        .filter(|agent| !agent.is_empty());
    let domains: Vec<String> = query
        .get("domain")
        .map(|raw| comma_list(raw).map(str::to_string).collect())
        .unwrap_or_default();
    request.domains = match parse_domains(&domains, agent_type.as_deref()) {
        Ok(parsed) => parsed,
        Err(error) => return memory_failure(error),
    };
    request.agent_type = agent_type;
    let lexical = flag_param(query, "lexical", false);
    let retriever = scope.hub.retriever(
        &scope.store,
        scope
            .project
            .root
            .is_dir()
            .then(|| scope.project.root.clone()),
        lexical,
    );
    match retriever.search(&request) {
        Ok(hits) => {
            let packed = pack(hits, number_param(query, "budget", DEFAULT_SEARCH_BUDGET));
            (
                STATUS_OK,
                json!({
                    "project": scope.project.key,
                    "query": text,
                    "usedTokens": packed.used_tokens,
                    "budgetTokens": packed.budget_tokens,
                    "dropped": packed.dropped,
                    "hits": packed.hits.iter().map(HitView::from).collect::<Vec<_>>(),
                }),
            )
        }
        Err(error) => memory_failure(error),
    }
}

fn serialized(result: aidp_memory::error::Result<impl Serialize>) -> Reply {
    match result.and_then(|value| Ok(serde_json::to_value(value)?)) {
        Ok(value) => (STATUS_OK, value),
        Err(error) => memory_failure(error),
    }
}

fn graph_query(project: &str, query: &HashMap<String, String>) -> Result<GraphQuery, Reply> {
    let optional = |name: &str| query.get(name).filter(|value| !value.trim().is_empty());
    let required = |name: &str| {
        optional(name)
            .ok_or_else(|| ApiError::refused(STATUS_BAD_REQUEST, format!("`{name}` is required")))
    };
    let number = |name: &str, default: usize| {
        optional(name).map_or(Ok(default), |value| {
            value.parse::<usize>().map_err(|_| {
                ApiError::refused(STATUS_BAD_REQUEST, format!("`{name}` must be a number"))
            })
        })
    };
    Ok(GraphQuery {
        project: project.to_string(),
        action: GraphAction::parse(required("action")?).map_err(memory_failure)?,
        symbol: required("symbol")?.clone(),
        target: optional("target").cloned(),
        depth: number("depth", DEFAULT_DEPTH)?,
        limit: number(QUERY_LIMIT, DEFAULT_LIMIT)?,
    })
}

fn graph(scope: &Scope, query: &HashMap<String, String>) -> Reply {
    match graph_query(&scope.project.key, query) {
        Ok(request) => serialized(code_graph::query(&scope.store, &request)),
        Err(reply) => reply,
    }
}

fn import_scip(scope: &Scope, body: &Value) -> Reply {
    let request: ImportScipRequest = match parse_body(body.clone()) {
        Ok(request) => request,
        Err(error) => return error.reply(),
    };
    let relative = Path::new(&request.path);
    if !relative
        .components()
        .all(|part| matches!(part, Component::Normal(_) | Component::CurDir))
    {
        return ApiError::refused(STATUS_BAD_REQUEST, OUTSIDE_PROJECT);
    }
    let (Ok(root), Ok(path)) = (
        scope.project.root.canonicalize(),
        scope.project.root.join(relative).canonicalize(),
    ) else {
        return ApiError::refused(STATUS_NOT_FOUND, NO_SCIP_INDEX);
    };
    if !path.starts_with(&root) {
        return ApiError::refused(STATUS_BAD_REQUEST, OUTSIDE_PROJECT);
    }
    if !path.is_file() {
        return ApiError::refused(STATUS_NOT_FOUND, NO_SCIP_INDEX);
    }
    serialized(code_graph::import_scip(
        &scope.store,
        &scope.project.key,
        &path,
    ))
}

fn reindex(scope: &Scope, body: &Value) -> Reply {
    if !scope.project.root.is_dir() {
        return ApiError::refused(STATUS_NOT_FOUND, "project folder not found");
    }
    let asked: ReindexRequest = lenient_body(body);
    let sources = match asked.source.as_deref() {
        Some(raw) => match Source::parse_list(raw) {
            Ok(sources) => sources,
            Err(error) => return memory_failure(error),
        },
        None => Vec::new(),
    };
    if scope.hub.reindexing() {
        return ApiError::refused(STATUS_CONFLICT, "a re-index is already running");
    }
    let job = ReindexJob::files(
        scope.project.clone(),
        sources,
        asked.full,
        ReindexTrigger::Api,
    );
    match scope.hub.enqueue_reindex(job) {
        Enqueued::Started => (
            STATUS_ACCEPTED,
            json!({ "ok": true, "started": true, "project": scope.project.key }),
        ),
        Enqueued::Queued | Enqueued::Duplicate => {
            ApiError::refused(STATUS_CONFLICT, "a re-index is already running")
        }
        Enqueued::NotStarted => {
            ApiError::refused(STATUS_INTERNAL, "the re-index worker did not start")
        }
    }
}

/// The cache key of a listing: the project and the sorted filters.
fn listing_key(project: &str, query: &HashMap<String, String>) -> String {
    let mut filters: Vec<String> = query
        .iter()
        .filter(|(name, _)| name.as_str() != QUERY_PROJECT)
        .map(|(name, value)| format!("{name}={value}"))
        .collect();
    filters.sort();
    format!("{project}?{}", filters.join("&"))
}

/// `GET /api/memory`, answered from the stale-while-revalidate cache of the app.
fn cached_list(app: &App, requested: Option<&str>, query: &HashMap<String, String>) -> Reply {
    let project = match resolve_project(app, requested) {
        Ok(project) => project,
        Err(reply) => return reply,
    };
    let key = listing_key(&project.name, query);
    let (hub, project_ref, filters) = (
        app.memory.clone(),
        MemoryHub::project_ref(&project),
        query.clone(),
    );
    app.route_caches
        .memory
        .get(key, move || {
            let store = hub.store().map_err(memory_failure)?;
            let scope = Scope {
                hub,
                store,
                project: project_ref,
            };
            match list(&scope, &filters) {
                reply if reply.0 == STATUS_OK => Ok(reply),
                reply => Err(reply),
            }
        })
        .unwrap_or_else(|reply| reply)
}

/// Answers the `/api/memory` and `/api/rag` routes; `None` for any other path.
pub fn handle(
    app: &App,
    method: &Method,
    path: &str,
    query: &HashMap<String, String>,
    body: &Value,
) -> Option<Reply> {
    let segments = api_segments(path);
    let segments: Vec<&str> = segments.iter().map(String::as_str).collect();
    let (head, rest) = segments.split_first()?;
    let known = match *head {
        MEMORY_SEGMENT => true,
        RAG_SEGMENT => matches!(
            (method, rest),
            (Method::Get, ["search" | GRAPH_SEGMENT])
                | (Method::Post, ["reindex" | IMPORT_SCIP_SEGMENT])
        ),
        _ => false,
    };
    if !known {
        return None;
    }
    let requested = query
        .get(QUERY_PROJECT)
        .map(String::as_str)
        .or_else(|| body.get(QUERY_PROJECT).and_then(Value::as_str))
        .filter(|name| !name.is_empty());
    if *head == MEMORY_SEGMENT {
        if *method == Method::Get && rest.is_empty() {
            return Some(cached_list(app, requested, query));
        }
        if *method != Method::Get {
            app.route_caches.memory.clear();
        }
    }
    let scope = match scope(app, requested) {
        Ok(scope) => scope,
        Err(reply) => return Some(reply),
    };
    if *head == RAG_SEGMENT {
        return Some(match rest {
            ["search"] => search(&scope, query),
            [GRAPH_SEGMENT] => graph(&scope, query),
            [IMPORT_SCIP_SEGMENT] => import_scip(&scope, body),
            _ => reindex(&scope, body),
        });
    }
    memory_route(&scope, method, rest, query, body)
}

#[cfg(test)]
#[path = "../tests/unit/memory_routes_tests.rs"]
mod tests;
