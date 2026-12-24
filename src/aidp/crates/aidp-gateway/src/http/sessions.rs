//! Sessions, their files, git and streams, the external sessions, the terminals and the queue.

use super::*;
use crate::models::constants::general_settings::DEFAULT_PERMISSION_MODE;
use crate::models::constants::session_checkpoints as ckpt;
use crate::models::constants::session_events::EVENTS_PAGE_SIZE;
use crate::models::constants::session_reject::UNKNOWN_SESSION_STATUS;

pub(super) const CONTENT_TYPE_MARKDOWN: &str = "text/markdown; charset=utf-8";
pub(super) const CONTENT_TYPE_TEXT: &str = "text/plain; charset=utf-8";
pub(super) const QUERY_PROJECT_ID: &str = "projectId";
pub(super) const QUERY_TEXT: &str = "q";
pub(super) const QUERY_FILE: &str = "file";
pub(super) const QUERY_PR: &str = "pr";
pub(super) const QUEUE_ENTRY_NOT_FOUND: &str = "queue entry not found";
pub(super) const NO_DIFF_MESSAGE: &str = "no diff for that file";
pub(super) const NO_RUN_LINKED_MESSAGE: &str = "no vault run linked to this session";
/// `stream` value of an overflow event raised by a session stream.
pub(super) const SSE_STREAM_SESSION: &str = "session";

pub(super) fn route(request: ApiRequest<'_>) -> anyhow::Result<Reply> {
    let ApiRequest {
        app,
        method,
        segs,
        q,
        body,
        ..
    } = request;
    let qs = |key: &str| text_param(q, key);
    let qn = |key: &str, default: usize| number_param(q, key, default);
    Ok(match (method.clone(), segs) {
        (Method::Get, ["sessions", SEGMENT_LAUNCH_DEFAULTS]) => {
            let Some(view) = crate::provider_settings::current_view(app) else {
                return Ok(api_err(anyhow!(PROVIDERS_CONFIG_INVALID)));
            };
            let provider = crate::launch_defaults::pick(&view, qs(QUERY_PROVIDER).as_deref());
            let runner = provider.and_then(|picked| {
                app.sessions
                    .providers()
                    .into_iter()
                    .find(|p| p.id() == picked.id)
            });
            if let Some(runner) = &runner {
                if qs(QUERY_REFRESH).as_deref() == Some(QUERY_REFRESH_ON) {
                    if let Err(error) = runner.refresh_models() {
                        return Ok(api_err(ApiError {
                            status: ApiStatus::Upstream,
                            message: error.to_string(),
                        }));
                    }
                }
            }
            let models = runner.map(|p| p.models()).unwrap_or_default();
            let mode = crate::general_settings::stored()["sessions"]["default_permission_mode"]
                .as_str()
                .unwrap_or(DEFAULT_PERMISSION_MODE)
                .to_string();
            Reply::Json(
                STATUS_OK,
                json!(crate::launch_defaults::resolve(
                    &view, provider, models, &mode
                )),
            )
        }
        (Method::Get, ["sessions", "search"]) => {
            use crate::models::constants::session_search as ss;
            let records = unified_records(app, None, 200);
            let files =
                match listed_external_sessions(&app.sessions, &app.vault_root, &app.state_dir) {
                    Ok(files) => files,
                    Err(error) => return Ok(api_err(error)),
                };
            let unified = crate::unified_sessions::merge(files, records, None);
            let projects = app.projects.list();
            let providers_list = app.sessions.providers();
            let params = crate::session_search::SearchParams {
                query: qs(ss::QUERY_TEXT).unwrap_or_default(),
                providers: qs(ss::QUERY_PROVIDER).into_iter().collect(),
                projects: qs(ss::QUERY_PROJECT).into_iter().collect(),
                days: qs(ss::QUERY_DAYS).and_then(|v| v.parse::<u32>().ok()),
                roles: crate::session_search::parse_roles(qs(ss::QUERY_ROLE).as_deref()),
                limit: qn(ss::QUERY_LIMIT, ss::DEFAULT_LIMIT),
                offset: qn(ss::QUERY_OFFSET, 0),
            };
            let response = crate::session_search::execute_search(
                &unified,
                &projects,
                params,
                chrono::Utc::now(),
                |session| {
                    if let Some(daemon_id) = session.daemon_id.as_deref() {
                        let events = app.sessions.events(daemon_id);
                        if !events.is_empty() {
                            return events;
                        }
                    }
                    if session.cwd.is_empty() {
                        return Vec::new();
                    }
                    providers_list
                        .iter()
                        .find(|p| p.id() == session.provider)
                        .and_then(|p| p.session_history(&session.cwd, &session.id).ok())
                        .unwrap_or_default()
                },
            );
            Reply::Json(STATUS_OK, json!(response))
        }
        (Method::Get, ["sessions", "unified"]) => {
            let want = Some(qn(QUERY_LIMIT, DEFAULT_LIMIT))
                .filter(|n| *n > 0)
                .unwrap_or(DEFAULT_LIMIT);
            let origin = qs(QUERY_ORIGIN);
            let records = unified_records(app, origin.as_deref(), want);
            let transcripts = origin.as_deref().is_none_or(|kind| kind == ORIGIN_EXTERNAL);
            let files = if transcripts {
                match listed_external_sessions(&app.sessions, &app.vault_root, &app.state_dir) {
                    Ok(files) => files,
                    Err(error) => return Ok(api_err(error)),
                }
            } else {
                Vec::new()
            };
            let mut body = json!(crate::unified_sessions::merge(
                files,
                records,
                origin.as_deref()
            ));
            for row in body.as_array_mut().into_iter().flatten() {
                let events = row["daemonId"]
                    .as_str()
                    .and_then(|id| app.sessions.live_events(id));
                if let Some(session) = row.get_mut("session") {
                    crate::session_activity::tag_active_subagents(session, events);
                }
            }
            Reply::Json(STATUS_OK, body)
        }
        (Method::Get, ["sessions"]) => {
            let want = Some(qn(QUERY_LIMIT, 200)).filter(|n| *n > 0).unwrap_or(200);
            let status = qs(QUERY_STATUS)
                .map(|text| {
                    SessionStatus::parse(&text)
                        .ok_or_else(|| anyhow!("{UNKNOWN_SESSION_STATUS}: {text}"))
                })
                .transpose()?;
            let query = crate::models::SessionQuery {
                status,
                project_id: qs(QUERY_PROJECT_ID),
                text: qs(QUERY_TEXT),
                ..Default::default()
            };
            let found = visible_sessions(app, &query, want);
            let mut body = json!(found);
            for (value, record) in body.as_array_mut().into_iter().flatten().zip(&found) {
                if record.status.is_live() {
                    crate::session_activity::tag_active_subagents(
                        value,
                        app.sessions.live_events(&record.id),
                    );
                }
            }
            Reply::Json(STATUS_OK, body)
        }
        (Method::Post, ["sessions"]) => {
            let mut r =
                StartRequest::from_public_body(body).map_err(|e| anyhow!("invalid body: {e}"))?;
            if r.origin.is_none() {
                r.origin = Some(Origin::new(ORIGIN_API));
            }
            r.auto_approve_gates = sanitize_auto_approve_gates(r.auto_approve_gates);
            match app.launcher.launch(r, false) {
                Ok(launched) => launched_reply(launched),
                Err(e) => api_err(e),
            }
        }
        (Method::Get, ["sessions", "commands"]) => match qs("cwd") {
            None => err(
                STATUS_BAD_REQUEST,
                crate::models::constants::slash_commands::CWD_REQUIRED,
            ),
            Some(cwd) => {
                let registered_servers = app
                    .sessions
                    .mcp_configurations()
                    .resolve(None)
                    .ok()
                    .flatten()
                    .map(|c| c.servers.iter().map(|s| s.name.clone()).collect())
                    .unwrap_or_default();
                let home = aidp_util::paths::home_dir();
                let local = crate::slash_commands::local_app_data();
                let sources = crate::slash_commands::SlashCommandSources {
                    cwd: std::path::Path::new(&cwd),
                    home: home.as_deref(),
                    local_app_data: local.as_deref(),
                    registered_servers,
                };
                let items = crate::slash_commands::collect(&[], &sources);
                Reply::Json(
                    STATUS_OK,
                    serde_json::to_value(crate::models::slash_command_list::SlashCommandList {
                        items,
                    })?,
                )
            }
        },
        (Method::Get, ["sessions", id]) => match app.sessions.get(id) {
            Some(s) => Reply::Json(STATUS_OK, json!(s)),
            None => err(STATUS_NOT_FOUND, SESSION_NOT_FOUND),
        },
        (Method::Get, ["sessions", id, "events"]) => {
            if app.sessions.get(id).is_none() {
                err(STATUS_NOT_FOUND, SESSION_NOT_FOUND)
            } else {
                Reply::Json(STATUS_OK, json!(app.sessions.events(id)))
            }
        }
        (Method::Get, ["sessions", id, "commands"]) => match app.sessions.get(id) {
            None => err(STATUS_NOT_FOUND, SESSION_NOT_FOUND),
            Some(rec) => {
                let registered_servers = app
                    .sessions
                    .mcp_configurations()
                    .resolve(rec.mcp_config_id.as_deref())
                    .ok()
                    .flatten()
                    .map(|c| c.servers.iter().map(|s| s.name.clone()).collect())
                    .unwrap_or_default();
                let home = aidp_util::paths::home_dir();
                let local = crate::slash_commands::local_app_data();
                let sources = crate::slash_commands::SlashCommandSources {
                    cwd: std::path::Path::new(&rec.cwd),
                    home: home.as_deref(),
                    local_app_data: local.as_deref(),
                    registered_servers,
                };
                let items = crate::slash_commands::collect_for_provider(
                    &app.sessions.events(id),
                    &sources,
                    rec.provider.as_deref(),
                );
                Reply::Json(
                    STATUS_OK,
                    serde_json::to_value(crate::models::slash_command_list::SlashCommandList {
                        items,
                    })?,
                )
            }
        },
        (Method::Get, ["sessions", id, "stream"]) => {
            if app.sessions.get(id).is_none() {
                err(STATUS_NOT_FOUND, SESSION_NOT_FOUND)
            } else {
                Reply::Stream(Box::new(session_stream(app, id)))
            }
        }
        (Method::Post, ["sessions", id, "resume"]) => resume(app, id, &body),
        (Method::Post, ["sessions", id, "mode"]) => match app.sessions.get(id) {
            None => err(STATUS_NOT_FOUND, SESSION_NOT_FOUND),
            Some(rec) if rec.is_automatic() && rec.status.is_live() => {
                err(STATUS_CONFLICT, ckpt::RELAUNCH_BREAKS_RUN)
            }
            Some(rec) => {
                let req: crate::models::set_mode_request::SetModeRequest =
                    serde_json::from_value(body).map_err(|e| anyhow!("invalid body: {e}"))?;
                let target = match req.mode.trim() {
                    "plan" => aidp_agents::PermissionMode::Plan,
                    "build" => aidp_agents::PermissionMode::AcceptEdits,
                    other => match aidp_agents::PermissionMode::parse(other) {
                        Some(mode) => mode,
                        None => return Ok(err(STATUS_BAD_REQUEST, ckpt::MODE_EXPECTED)),
                    },
                };
                let runner = crate::provider_settings::current_view(app)
                    .and_then(|view| {
                        view.providers
                            .into_iter()
                            .find(|p| Some(p.id.as_str()) == rec.provider.as_deref())
                    })
                    .and_then(|p| p.runner);
                if target == aidp_agents::PermissionMode::Plan
                    && !crate::launch_defaults::supports_plan(runner)
                {
                    return Ok(err(STATUS_CONFLICT, ckpt::MODE_PLAN_UNAVAILABLE));
                }
                let custom_prompt = req.prompt.filter(|p| !p.trim().is_empty());
                if rec.permission_mode == target.as_wire_str() && custom_prompt.is_none() {
                    return Ok(Reply::Json(
                        STATUS_OK,
                        serde_json::to_value(aidp_api_types::SetModeResponse {
                            session_id: id.to_string(),
                            permission_mode: rec.permission_mode,
                            switched: false,
                            note: None,
                        })?,
                    ));
                }
                if rec.session_id_for_resume().is_none() {
                    return Ok(err(STATUS_CONFLICT, ckpt::MODE_NO_RESUME_ID));
                }
                if rec.status.is_live() {
                    if let Err(error) = app.sessions.cancel(id) {
                        return Ok(api_err(error));
                    }
                    if !wait_until_stopped(app, id) {
                        return Ok(err(STATUS_CONFLICT, ckpt::MODE_STOP_TIMEOUT));
                    }
                }
                let prompt = custom_prompt.unwrap_or_else(|| {
                    if target == aidp_agents::PermissionMode::Plan {
                        ckpt::MODE_PROMPT_PLAN.to_string()
                    } else {
                        ckpt::MODE_PROMPT_BUILD.to_string()
                    }
                });
                let start_req = StartRequest {
                    project_id: rec.project_id.clone(),
                    engine: Some(ENGINE_PROMPT.to_string()),
                    prompt: Some(prompt),
                    permission_mode: Some(target.as_wire_str().to_string()),
                    model: rec.model.clone(),
                    effort: rec.effort.clone(),
                    max_budget_usd: rec.max_budget_usd,
                    resume_from: Some(rec.id.clone()),
                    workspace: Some(crate::models::WorkspaceRequest {
                        kind: crate::models::enums::WorkspaceKind::Path,
                        ticket: None,
                        name: None,
                        path: Some(rec.cwd.clone()),
                    }),
                    origin: Some(rec.origin.clone()),
                    auto_close: Some(rec.auto_close),
                    title: rec.title.clone(),
                    provider: rec.provider.clone(),
                    mcp_config_id: rec.mcp_config_id.clone(),
                    ..Default::default()
                };
                match app.sessions.start(start_req) {
                    Ok(launched) => Reply::Json(
                        STATUS_OK,
                        serde_json::to_value(aidp_api_types::SetModeResponse {
                            session_id: launched.id().to_string(),
                            permission_mode: target.as_wire_str().to_string(),
                            switched: true,
                            note: Some(
                                if target == aidp_agents::PermissionMode::Plan {
                                    ckpt::MODE_NOTE_PLAN
                                } else {
                                    ckpt::MODE_NOTE_BUILD
                                }
                                .to_string(),
                            ),
                        })?,
                    ),
                    Err(error) => api_err(error),
                }
            }
        },
        (Method::Post, ["sessions", id, "model"]) => match app.sessions.get(id) {
            None => err(STATUS_NOT_FOUND, SESSION_NOT_FOUND),
            Some(rec) if rec.is_automatic() && rec.status.is_live() => {
                err(STATUS_CONFLICT, ckpt::RELAUNCH_BREAKS_RUN)
            }
            Some(rec) => {
                let pick = |name: &str| {
                    body[name]
                        .as_str()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                };
                let (model, effort) = (pick("model"), pick("effort"));
                if model.is_none() && effort.is_none() {
                    return Ok(err(STATUS_BAD_REQUEST, "model or effort required"));
                }
                if let Err(error) = app.sessions.set_model(id, model, effort) {
                    return Ok(api_err(error));
                }
                let rec = app.sessions.get(id).unwrap_or(rec);
                let mut switched = false;
                let mut new_id = id.to_string();
                if rec.status.is_live() && rec.session_id_for_resume().is_some() {
                    if let Err(error) = app.sessions.cancel(id) {
                        return Ok(api_err(error));
                    }
                    if !wait_until_stopped(app, id) {
                        return Ok(err(STATUS_CONFLICT, ckpt::MODE_STOP_TIMEOUT));
                    }
                    let start_req = StartRequest {
                        project_id: rec.project_id.clone(),
                        engine: Some(ENGINE_PROMPT.to_string()),
                        prompt: Some(ckpt::MODEL_PROMPT.to_string()),
                        permission_mode: Some(rec.permission_mode.clone()),
                        model: rec.model.clone(),
                        effort: rec.effort.clone(),
                        max_budget_usd: rec.max_budget_usd,
                        resume_from: Some(rec.id.clone()),
                        workspace: Some(crate::models::WorkspaceRequest {
                            kind: crate::models::enums::WorkspaceKind::Path,
                            ticket: None,
                            name: None,
                            path: Some(rec.cwd.clone()),
                        }),
                        origin: Some(rec.origin.clone()),
                        auto_close: Some(rec.auto_close),
                        title: rec.title.clone(),
                        provider: rec.provider.clone(),
                        mcp_config_id: rec.mcp_config_id.clone(),
                        ..Default::default()
                    };
                    match app.sessions.start(start_req) {
                        Ok(launched) => new_id = launched.id().to_string(),
                        Err(error) => return Ok(api_err(error)),
                    }
                    switched = true;
                }
                Reply::Json(
                    STATUS_OK,
                    json!({ "sessionId": new_id, "model": rec.model, "effort": rec.effort, "restarted": switched }),
                )
            }
        },
        (Method::Post, ["sessions", id, "files"]) => {
            let name = body["filename"].as_str().unwrap_or_default();
            let data = body["dataBase64"].as_str().unwrap_or_default();
            if name.trim().is_empty() || data.is_empty() {
                return Ok(err(STATUS_BAD_REQUEST, "filename and dataBase64 required"));
            }
            match app.sessions.save_upload(id, name, data) {
                Ok(path) => Reply::Json(STATUS_OK, json!({ "path": path.to_string_lossy() })),
                Err(error) => err(STATUS_BAD_REQUEST, error.to_string()),
            }
        }
        (Method::Get, ["sessions", id, "subagent-transcript"]) => {
            if app.sessions.get(id).is_none() {
                err(STATUS_NOT_FOUND, SESSION_NOT_FOUND)
            } else {
                match crate::builtin_providers::hermes_transcript(&qs("path").unwrap_or_default()) {
                    Some(text) => Reply::Json(STATUS_OK, json!({ "text": text })),
                    None => err(STATUS_NOT_FOUND, "transcript not found"),
                }
            }
        }
        (Method::Post, ["sessions", id, "fork"]) => match app.sessions.get(id) {
            None => err(STATUS_NOT_FOUND, SESSION_NOT_FOUND),
            Some(rec) => {
                let req: crate::models::fork_session_request::ForkSessionRequest =
                    serde_json::from_value(body).map_err(|e| anyhow!("invalid body: {e}"))?;
                let supports_fork = app
                    .sessions
                    .provider_capabilities(rec.provider.as_deref())
                    .is_some_and(|c| c.fork);
                if !supports_fork {
                    return Ok(err(STATUS_CONFLICT, ckpt::FORK_UNAVAILABLE));
                }
                if rec.session_id_for_resume().is_none() {
                    return Ok(err(STATUS_CONFLICT, ckpt::FORK_NO_RESUME_ID));
                }
                if rec.status.is_live() || live_sharing_cwd(app, id, &rec.cwd) {
                    return Ok(err(STATUS_CONFLICT, ckpt::BLOCKED_FORK_LIVE_SOURCE));
                }
                let prompt = req
                    .prompt
                    .filter(|p| !p.trim().is_empty())
                    .unwrap_or_else(|| match req.turn {
                        Some(turn) => format!("Bifurcation demandée depuis le tour {turn}. Continue à partir de ce contexte."),
                        None => ckpt::FORK_PROMPT_DEFAULT.to_string(),
                    });
                let base_title = rec.title.as_deref().unwrap_or(&rec.id);
                let start_req = StartRequest {
                    project_id: rec.project_id.clone(),
                    engine: Some(ENGINE_PROMPT.to_string()),
                    prompt: Some(prompt),
                    permission_mode: Some(rec.permission_mode.clone()),
                    model: rec.model.clone(),
                    effort: rec.effort.clone(),
                    max_budget_usd: rec.max_budget_usd,
                    resume_from: Some(rec.id.clone()),
                    fork_session: true,
                    workspace: Some(crate::models::WorkspaceRequest {
                        kind: crate::models::enums::WorkspaceKind::Path,
                        ticket: None,
                        name: None,
                        path: Some(rec.cwd.clone()),
                    }),
                    origin: Some(Origin::new(ORIGIN_UI)),
                    auto_close: Some(false),
                    title: Some(format!("{base_title} {}", ckpt::FORK_TITLE_SUFFIX)),
                    provider: rec.provider.clone(),
                    mcp_config_id: rec.mcp_config_id.clone(),
                    ..Default::default()
                };
                match app.sessions.start(start_req) {
                    Ok(launched) => Reply::Json(
                        STATUS_OK,
                        serde_json::to_value(aidp_api_types::ForkSessionResponse {
                            id: launched.id().to_string(),
                            status: launched.status().to_string(),
                            note: req.turn.map(|turn| {
                                format!("Bifurcation lancée via --fork-session (tour {turn} ; Claude CLI bifurque depuis l'état complet du transcript).")
                            }),
                        })?,
                    ),
                    Err(error) => api_err(error),
                }
            }
        },
        (Method::Get, ["sessions", id, "checkpoints"]) => match app.sessions.get(id) {
            None => err(STATUS_NOT_FOUND, SESSION_NOT_FOUND),
            Some(rec) => {
                let cwd = std::path::Path::new(&rec.cwd);
                let (is_worktree, root) = crate::changes::worktree_info(cwd);
                let guard = crate::session_checkpoints::rewind_guard(
                    root.is_some(),
                    is_worktree,
                    rec.status.is_live(),
                );
                let provider_caps = app.sessions.provider_capabilities(rec.provider.as_deref());
                let supports_fork = provider_caps.is_some_and(|c| c.fork);
                let has_session_id = rec.session_id_for_resume().is_some();
                let can_fork = supports_fork && has_session_id;
                let fork_blocked_reason = if !supports_fork {
                    Some("Bifurcation non disponible pour ce fournisseur.".to_string())
                } else if !has_session_id {
                    Some("Identifiant de session fournisseur absent.".to_string())
                } else {
                    None
                };
                let provider_supports_conversation_rewind = can_fork;
                let checkpoints = crate::session_checkpoints::list_checkpoints(cwd, id);
                Reply::Json(
                    STATUS_OK,
                    serde_json::to_value(aidp_api_types::SessionCheckpointsResponse {
                        can_rewind: guard.is_ok(),
                        blocked_reason: guard.err().map(str::to_string),
                        provider_supports_conversation_rewind,
                        can_fork,
                        fork_blocked_reason,
                        checkpoints,
                    })?,
                )
            }
        },
        (Method::Post, ["sessions", id, "rewind"]) => match app.sessions.get(id) {
            None => err(STATUS_NOT_FOUND, SESSION_NOT_FOUND),
            Some(rec) => {
                let req: crate::models::rewind_request::RewindRequest =
                    serde_json::from_value(body).map_err(|e| anyhow!("invalid body: {e}"))?;
                let cwd = std::path::Path::new(&rec.cwd);
                let (is_worktree, root) = crate::changes::worktree_info(cwd);
                if let Err(reason) = crate::session_checkpoints::rewind_guard(
                    root.is_some(),
                    is_worktree,
                    rec.status.is_live(),
                ) {
                    return Ok(err(STATUS_CONFLICT, reason));
                }
                if live_sharing_cwd(app, id, &rec.cwd) {
                    return Ok(err(STATUS_CONFLICT, ckpt::BLOCKED_SHARED_CWD));
                }
                let checkpoints = crate::session_checkpoints::list_checkpoints(cwd, id);
                let Some(ckpt_found) = checkpoints.into_iter().find(|c| c.turn == req.turn) else {
                    return Ok(err(STATUS_NOT_FOUND, ckpt::CHECKPOINT_NOT_FOUND));
                };
                if let Err(error) = crate::session_checkpoints::create_checkpoint(
                    cwd,
                    id,
                    ckpt::SAFETY_TURN,
                    ckpt::SAFETY_LABEL,
                ) {
                    return Ok(api_err(error));
                }
                if let Err(error) =
                    crate::session_checkpoints::restore_worktree(cwd, &ckpt_found.sha)
                {
                    return Ok(api_err(error));
                }
                let (conversation_rewound, new_session_id, note) = match req.mode {
                    aidp_api_types::RewindMode::CodeOnly => (false, None, None),
                    aidp_api_types::RewindMode::CodeAndConversation => {
                        let can_claude = rec.provider.as_deref()
                            == Some(aidp_agents::config::CLAUDE_PROVIDER)
                            && rec.session_id_for_resume().is_some();
                        if can_claude {
                            let start_req = StartRequest {
                                project_id: rec.project_id.clone(),
                                engine: Some(ENGINE_PROMPT.to_string()),
                                prompt: Some(format!(
                                    "{} {}.",
                                    ckpt::REWIND_FORK_PROMPT_PREFIX,
                                    req.turn
                                )),
                                permission_mode: Some(rec.permission_mode.clone()),
                                model: rec.model.clone(),
                                effort: rec.effort.clone(),
                                max_budget_usd: rec.max_budget_usd,
                                resume_from: Some(rec.id.clone()),
                                fork_session: true,
                                workspace: Some(crate::models::WorkspaceRequest {
                                    kind: crate::models::enums::WorkspaceKind::Path,
                                    ticket: None,
                                    name: None,
                                    path: Some(rec.cwd.clone()),
                                }),
                                origin: Some(Origin::new(ORIGIN_UI)),
                                auto_close: Some(false),
                                provider: rec.provider.clone(),
                                mcp_config_id: rec.mcp_config_id.clone(),
                                ..Default::default()
                            };
                            match app.sessions.start(start_req) {
                                Ok(launched) => (
                                    true,
                                    Some(launched.id().to_string()),
                                    Some(ckpt::NOTE_CLAUDE_FORK_LIMIT.to_string()),
                                ),
                                Err(error) => return Ok(api_err(error)),
                            }
                        } else {
                            (
                                false,
                                None,
                                Some(ckpt::NOTE_CONVERSATION_NOT_REWOUND.to_string()),
                            )
                        }
                    }
                };
                Reply::Json(
                    STATUS_OK,
                    serde_json::to_value(aidp_api_types::RewindResponse {
                        ok: true,
                        turn: req.turn,
                        sha: ckpt_found.sha,
                        conversation_rewound,
                        new_session_id,
                        note,
                    })?,
                )
            }
        },
        (Method::Patch, ["sessions", id]) => match app.sessions.patch(id, &body) {
            Some(s) => Reply::Json(STATUS_OK, json!(s)),
            None => err(STATUS_NOT_FOUND, SESSION_NOT_FOUND),
        },
        (Method::Get, ["sessions", id, "export.md"]) => match app.sessions.export_markdown(id) {
            Some(md) => Reply::Text(STATUS_OK, md, CONTENT_TYPE_MARKDOWN),
            None => err(STATUS_NOT_FOUND, SESSION_NOT_FOUND),
        },
        (Method::Get, ["sessions", id, "changes"]) => match app.sessions.get(id) {
            None => err(STATUS_NOT_FOUND, SESSION_NOT_FOUND),
            Some(rec) => {
                let cwd = std::path::Path::new(&rec.cwd);
                if let Some(f) = qs(QUERY_FILE) {
                    let base = rec.start_sha.as_deref().unwrap_or("");
                    match crate::changes::file_diff(cwd, base, &f) {
                        Some(diff) => Reply::Text(STATUS_OK, diff, CONTENT_TYPE_TEXT),
                        None => err(STATUS_NOT_FOUND, NO_DIFF_MESSAGE),
                    }
                } else {
                    let want_pr = match qs(QUERY_PR) {
                        Some(v) => v != "0" && !v.eq_ignore_ascii_case("false"),
                        None => true,
                    };
                    let body = crate::changes::build_response(
                        cwd,
                        &rec.id,
                        &rec.cwd,
                        rec.start_sha.as_deref(),
                        want_pr,
                    );
                    Reply::Json(STATUS_OK, body)
                }
            }
        },
        (Method::Get, ["sessions", id, "diff"]) => match app.sessions.get(id) {
            None => err(STATUS_NOT_FOUND, SESSION_NOT_FOUND),
            Some(rec) => {
                let cwd = std::path::Path::new(&rec.cwd);
                let scope =
                    qs(crate::models::constants::session_git_ops::QUERY_SCOPE).unwrap_or_default();
                let diff = crate::changes::build_scoped_diff(cwd, rec.start_sha.as_deref(), &scope);
                Reply::Json(STATUS_OK, serde_json::to_value(diff)?)
            }
        },
        (Method::Post, ["sessions", id, "git", op @ ("stage" | "unstage" | "revert")]) => match app
            .sessions
            .get(id)
        {
            None => err(STATUS_NOT_FOUND, SESSION_NOT_FOUND),
            Some(rec) => {
                match serde_json::from_value::<crate::models::git_path_request::GitPathRequest>(
                    body,
                ) {
                    Err(error) => err(STATUS_BAD_REQUEST, format!("invalid body: {error}")),
                    Ok(request) => {
                        let cwd = std::path::Path::new(&rec.cwd);
                        let done = match *op {
                            "stage" => crate::session_git_ops::stage_file(cwd, &request.path),
                            "unstage" => crate::session_git_ops::unstage_file(cwd, &request.path),
                            _ => crate::session_git_ops::revert_file(cwd, &request.path),
                        };
                        match done {
                            Ok(()) => ok(),
                            Err(message) => err(STATUS_BAD_REQUEST, message),
                        }
                    }
                }
            }
        },
        (Method::Post, ["sessions", id, "git", "commit"]) => match app.sessions.get(id) {
            None => err(STATUS_NOT_FOUND, SESSION_NOT_FOUND),
            Some(rec) => {
                match serde_json::from_value::<crate::models::git_commit_request::GitCommitRequest>(
                    body,
                ) {
                    Err(error) => err(STATUS_BAD_REQUEST, format!("invalid body: {error}")),
                    Ok(request) => match crate::session_git_ops::commit_staged(
                        std::path::Path::new(&rec.cwd),
                        &request.message,
                    ) {
                        Ok(summary) => Reply::Json(
                            STATUS_OK,
                            serde_json::to_value(
                                crate::models::git_commit_response::GitCommitResponse { summary },
                            )?,
                        ),
                        Err(message) => err(STATUS_BAD_REQUEST, message),
                    },
                }
            }
        },
        (Method::Get, ["sessions", id, "activity"]) => match app.sessions.get(id) {
            None => err(STATUS_NOT_FOUND, SESSION_NOT_FOUND),
            Some(rec) if !rec.status.is_live() => Reply::Json(
                STATUS_OK,
                serde_json::to_value(aidp_api_types::SessionActivity::default())?,
            ),
            Some(_) => Reply::Json(
                STATUS_OK,
                serde_json::to_value(crate::session_activity::activity_from_events(
                    &app.sessions.events(id),
                ))?,
            ),
        },
        (Method::Get, ["sessions", id, "files", "list"]) => workspace_files(
            app.sessions.get(id).map(|record| record.cwd),
            SESSION_NOT_FOUND,
            q,
        )?,
        (Method::Get, ["sessions", id, "files"]) => match app.sessions.get(id) {
            None => err(STATUS_NOT_FOUND, SESSION_NOT_FOUND),
            Some(rec) => {
                let download = qs(crate::models::constants::session_media::QUERY_DOWNLOAD)
                    .is_some_and(|flag| {
                        crate::models::constants::session_media::DOWNLOAD_FLAGS
                            .contains(&flag.as_str())
                    });
                let roots = session_file_roots(app, id, &rec.cwd, download);
                match crate::session_media::read_session_file(
                    &qs("path").unwrap_or_default(),
                    &roots,
                    download,
                ) {
                    Ok(file) => Reply::Static(file),
                    Err(refusal) => refusal_reply(refusal),
                }
            }
        },
        (Method::Get, ["sessions", id, "files", "text"]) => match app.sessions.get(id) {
            None => err(STATUS_NOT_FOUND, SESSION_NOT_FOUND),
            Some(rec) => {
                let roots = session_file_roots(app, id, &rec.cwd, true);
                match crate::session_text_files::read_text(&qs("path").unwrap_or_default(), &roots)
                {
                    Ok(text) => Reply::Text(STATUS_OK, text, CONTENT_TYPE_TEXT),
                    Err(refusal) => refusal_reply(refusal),
                }
            }
        },
        (Method::Get, ["sessions", id, "elements"]) => match app.sessions.get(id) {
            None => err(STATUS_NOT_FOUND, SESSION_NOT_FOUND),
            Some(rec) => {
                let attachments =
                    crate::session_elements::attachments_in(&app.sessions.uploads_dir(id));
                let elements = crate::session_elements::elements_from_events(
                    &app.sessions.events(id),
                    &rec.cwd,
                    attachments,
                );
                Reply::Json(STATUS_OK, serde_json::to_value(elements)?)
            }
        },
        (Method::Get, ["sessions", id, "pr"]) => match app.sessions.get(id) {
            None => err(STATUS_NOT_FOUND, SESSION_NOT_FOUND),
            Some(rec) => {
                let cwd = std::path::Path::new(&rec.cwd);
                let refresh = qs(QUERY_REFRESH).as_deref() == Some(QUERY_REFRESH_ON);
                let Some(branch) = crate::changes::current_branch(cwd)
                    .filter(|branch| !crate::prs::is_detached_head(branch))
                else {
                    return Ok(Reply::Json(STATUS_OK, Value::Null));
                };
                match crate::prs::handle_branch_pr_cached(&app.pr_status, cwd, &branch, refresh) {
                    Ok(Some(status)) => Reply::Json(
                        STATUS_OK,
                        serde_json::to_value(crate::prs::session_pr_from_status(&branch, &status))?,
                    ),
                    Ok(None) => Reply::Json(STATUS_OK, Value::Null),
                    Err(error) => Reply::Json(error.status(), error.body()),
                }
            }
        },
        (Method::Get, ["sessions", id, "git"]) => match app.sessions.get(id) {
            None => err(STATUS_NOT_FOUND, SESSION_NOT_FOUND),
            Some(rec) => {
                let refresh = qs(QUERY_REFRESH).as_deref() == Some(QUERY_REFRESH_ON);
                let git = crate::prs::session_git(
                    &app.pr_status,
                    std::path::Path::new(&rec.cwd),
                    refresh,
                );
                Reply::Json(STATUS_OK, serde_json::to_value(git)?)
            }
        },
        (Method::Delete, ["sessions", id]) => {
            if app.sessions.delete(id) {
                ok()
            } else {
                err(STATUS_NOT_FOUND, SESSION_NOT_FOUND)
            }
        }
        (Method::Get, ["sessions", id, "run"]) => match app.sessions.get(id) {
            None => err(STATUS_NOT_FOUND, SESSION_NOT_FOUND),
            Some(rec) => match crate::runs::for_session_with_run_id(
                &rec.id,
                &rec.cwd,
                &rec.started_at,
                rec.workflow_run_id.as_deref(),
            ) {
                Some(payload) => Reply::Json(STATUS_OK, payload),
                None => err(STATUS_NOT_FOUND, NO_RUN_LINKED_MESSAGE),
            },
        },

        (Method::Get, ["remote-sessions"]) => {
            Reply::Json(STATUS_OK, json!(app.remote_sessions.list()))
        }
        (Method::Post, ["remote-sessions"]) => {
            let request: crate::models::remote_session_request::RemoteSessionRequest =
                serde_json::from_value(body)?;
            match (
                app.projects.get(&request.project_id),
                app.sessions.default_provider(),
            ) {
                (Some(project), Ok(provider)) => Reply::Json(
                    STATUS_OK,
                    json!(app
                        .remote_sessions
                        .start(&provider, &project, request.name.as_deref())),
                ),
                (Some(_), Err(error)) => api_err(ApiError {
                    status: ApiStatus::Config,
                    message: error.to_string(),
                }),
                (None, _) => err(STATUS_NOT_FOUND, PROJECT_NOT_FOUND),
            }
        }
        (Method::Delete, ["remote-sessions", id]) => {
            if app.remote_sessions.stop(id) {
                ok()
            } else {
                err(
                    STATUS_NOT_FOUND,
                    crate::models::constants::remote_sessions::REMOTE_SESSION_NOT_FOUND,
                )
            }
        }
        (Method::Get, ["terminals"]) => {
            Reply::Json(STATUS_OK, json!({ "items": app.terminals.list() }))
        }
        (Method::Post, ["terminals"]) => {
            let mut req: crate::terminals::StartTerminalRequest = serde_json::from_value(body)?;
            crate::owned_sessions::resolve_command(&mut req, &app.sessions.providers())?;
            let info = app.terminals.start(req)?;
            if let (false, Some(session_id)) = (info.provider.is_empty(), &info.provider_session_id)
            {
                if let Err(error) = crate::owned_sessions::record(
                    &app.state_dir,
                    &info.provider,
                    session_id,
                    &info.cwd,
                    &info.title,
                ) {
                    tracing::warn!(%error, "terminal session ownership not recorded");
                }
            }
            Reply::Json(STATUS_OK, json!(info))
        }
        (Method::Get, ["terminals", id, "stream"]) => {
            if app.terminals.get(id).is_none() {
                err(STATUS_NOT_FOUND, "terminal not found")
            } else {
                Reply::Stream(Box::new(terminal_stream(app, id)))
            }
        }
        (Method::Post, ["terminals", id, "input"]) => {
            let bytes = if let Some(b64) = body["b64"].as_str() {
                crate::terminals::decode_b64(b64).map_err(|_| anyhow!("invalid base64"))?
            } else if let Some(text) = body["text"].as_str() {
                text.as_bytes().to_vec()
            } else {
                return Err(anyhow!("b64 or text is required"));
            };
            match app.terminals.write_input(id, &bytes) {
                Ok(()) => ok(),
                Err(msg) => err(STATUS_NOT_FOUND, msg),
            }
        }
        (Method::Post, ["terminals", id, "resize"]) => {
            let cols = body["cols"].as_u64().unwrap_or(100) as u16;
            let rows = body["rows"].as_u64().unwrap_or(30) as u16;
            match app.terminals.resize(id, cols, rows) {
                Ok(()) => ok(),
                Err(msg) => err(STATUS_NOT_FOUND, msg),
            }
        }
        (Method::Delete, ["terminals", id]) => {
            if app.terminals.close(id) {
                ok()
            } else {
                err(STATUS_NOT_FOUND, "terminal not found")
            }
        }
        (
            Method::Get,
            [crate::routes::EXTERNAL_SESSIONS_SEGMENT] | [crate::routes::CLAUDE_SESSIONS_SEGMENT],
        ) => list_all_claude_sessions(&app.sessions, &app.vault_root, &app.state_dir),
        (Method::Get, ["provider-sessions", provider, id, "history"]) => {
            let Some(cwd) = qs("cwd").filter(|cwd| Path::new(cwd).is_absolute()) else {
                return Ok(err(STATUS_BAD_REQUEST, "cwd must be an absolute path"));
            };
            if !cwd_in_registered_project(&app.projects.list(), &cwd) {
                return Ok(err(STATUS_NOT_FOUND, PROJECT_NOT_FOUND));
            }
            let found = app
                .sessions
                .providers()
                .into_iter()
                .find(|candidate| candidate.id() == *provider);
            match found.map(|found| found.session_history(&cwd, id)) {
                None => err(STATUS_NOT_FOUND, "provider not found"),
                Some(Ok(events)) => Reply::Json(STATUS_OK, json!({ "events": events })),
                Some(Err(aidp_agents::AgentError::NotFound(message))) => {
                    err(STATUS_NOT_FOUND, message)
                }
                Some(Err(e)) => api_err(anyhow::Error::from(e)),
            }
        }
        (Method::Get, ["queue"]) => Reply::Json(
            STATUS_OK,
            json!(app.sessions.queue_list(qs(QUERY_PROJECT_ID).as_deref())),
        ),
        (Method::Post, ["queue", id, "promote"]) => match app.sessions.queue_promote(id) {
            Some(v) => Reply::Json(STATUS_OK, v),
            None => err(STATUS_NOT_FOUND, QUEUE_ENTRY_NOT_FOUND),
        },
        (Method::Post, ["queue", id, "cancel"]) => match app.sessions.queue_cancel(id) {
            Ok(Some(_)) => ok(),
            Ok(None) => err(STATUS_NOT_FOUND, QUEUE_ENTRY_NOT_FOUND),
            Err(error) => err(STATUS_INTERNAL, format!("{error:#}")),
        },

        _ => err(STATUS_NOT_FOUND, ROUTE_NOT_FOUND),
    })
}

/// True when `cwd` is a registered project path or a folder under one (worktrees); never with `..`.
pub(super) fn cwd_in_registered_project(projects: &[Project], cwd: &str) -> bool {
    let cwd = cwd.replace('\\', "/").to_lowercase();
    !cwd.split('/').any(|part| part == "..")
        && projects.iter().any(|project| {
            let root = project.path.replace('\\', "/").to_lowercase();
            let root = root.trim_end_matches('/');
            cwd == root
                || cwd
                    .strip_prefix(root)
                    .is_some_and(|rest| rest.starts_with('/'))
        })
}

/// The sessions the lists show: hidden ones are dropped before truncating to `want`.
pub(super) fn visible_sessions(
    app: &App,
    query: &crate::models::SessionQuery,
    want: usize,
) -> Vec<SessionRecord> {
    let mut fetch = want;
    loop {
        let mut found = app.sessions.query(&crate::models::SessionQuery {
            limit: Some(fetch),
            ..query.clone()
        });
        let fetched = found.len();
        found.retain(|record| {
            record.cwd.is_empty()
                || !crate::session_visibility::hidden_session_cwd(&record.cwd, &app.vault_root)
        });
        if found.len() >= want || fetched < fetch {
            found.truncate(want);
            return found;
        }
        fetch = fetch.saturating_mul(2);
    }
}

/// The daemon rows of the merged list: the newest `want` of the asked origins, plus every live one.
pub(super) fn unified_records(app: &App, origin: Option<&str>, want: usize) -> Vec<SessionRecord> {
    let origins = Some(crate::unified_sessions::daemon_origins(origin));
    let mut records: Vec<SessionRecord> = Vec::new();
    for status in [
        None,
        Some(SessionStatus::Running),
        Some(SessionStatus::WaitingUser),
        Some(SessionStatus::Idle),
    ] {
        let query = crate::models::SessionQuery {
            status,
            origins: origins.clone(),
            ..Default::default()
        };
        for record in visible_sessions(app, &query, want) {
            if !records.iter().any(|known| known.id == record.id) {
                records.push(record);
            }
        }
    }
    records
}

/// Every interactive session the registered providers stored on this machine, per provider newest first.
pub(super) fn listed_external_sessions(
    sessions: &SessionManager,
    vault: &Path,
    state_dir: &Path,
) -> Result<Vec<(String, aidp_agents::ExternalSessionSummary)>, ApiError> {
    if aidp_util::paths::home_dir().is_none() {
        return Err(ApiError {
            status: ApiStatus::Config,
            message: HOME_NOT_FOUND.to_string(),
        });
    }
    let providers = sessions.providers();
    let rows = provider_rows(&providers, state_dir);
    let mut listed: Vec<_> = providers
        .iter()
        .zip(&rows)
        .flat_map(|(provider, (_, owned))| {
            provider
                .list_all_external_sessions(owned)
                .into_iter()
                .map(|session| (provider.id().to_string(), session))
        })
        .collect();
    listed = crate::owned_sessions::keep_owners(
        listed,
        |session| session.id.as_str(),
        &crate::owned_sessions::owner_pairs(&rows),
    );
    listed.retain(|(_, session)| {
        session.cwd.is_empty()
            || !crate::session_visibility::hidden_session_cwd(&session.cwd, vault)
    });
    Ok(listed)
}

pub(super) fn list_all_claude_sessions(
    sessions: &SessionManager,
    vault: &Path,
    state_dir: &Path,
) -> Reply {
    match listed_external_sessions(sessions, vault, state_dir) {
        Ok(listed) => Reply::Json(STATUS_OK, tag_provider(listed)),
        Err(error) => api_err(error),
    }
}

/// Keeps only the gates in `SELF_APPROVABLE_GATES_FROM_HTTP`; applied to the public
/// `POST /api/sessions` body only. An empty result maps to `None`.
pub(super) fn sanitize_auto_approve_gates(gates: Option<Vec<String>>) -> Option<Vec<String>> {
    let filtered: Vec<String> = gates?
        .into_iter()
        .filter(|g| crate::sessions::SELF_APPROVABLE_GATES_FROM_HTTP.contains(&g.trim()))
        .collect();
    if filtered.is_empty() {
        None
    } else {
        Some(filtered)
    }
}

/// The roots a session may serve files from; `with_uploads` adds the folder of its attachments.
pub(super) fn session_file_roots(
    app: &App,
    id: &str,
    cwd: &str,
    with_uploads: bool,
) -> Vec<PathBuf> {
    let project_paths: Vec<PathBuf> = app
        .projects
        .list()
        .iter()
        .map(|project| PathBuf::from(&project.path))
        .collect();
    let base = crate::workspace_resolver::image_base_roots(&project_paths, Some(&app.vault_root));
    let mut roots = crate::session_images::image_roots(&base, app.sessions.images_dir(id), cwd);
    if with_uploads {
        roots.push(app.sessions.uploads_dir(id));
    }
    roots
}

pub(super) fn refusal_reply(refusal: crate::session_images::Refusal) -> Reply {
    use crate::session_images::Refusal;
    match refusal {
        Refusal::BadRequest(message) => err(STATUS_BAD_REQUEST, message),
        Refusal::Forbidden(message) => err(STATUS_FORBIDDEN, message),
        Refusal::NotFound => err(STATUS_NOT_FOUND, "file not found"),
        Refusal::TooLarge => err(STATUS_TOO_LARGE, "file too large"),
        Refusal::Unsupported(message) => err(STATUS_UNSUPPORTED, message),
    }
}

/// Replays buffered PTY bytes, then streams live chunks and exit over SSE.
pub(super) fn terminal_stream(app: &Arc<App>, id: &str) -> ChanReader {
    let (tx, rx) = sync_channel::<Vec<u8>>(SSE_CHANNEL_CAPACITY);
    let app = app.clone();
    let id = id.to_string();
    thread::spawn(move || {
        let forward =
            |frame: Vec<u8>| forward_frame(&app, &tx, frame, "terminal", Some(id.as_str()));
        let Some((replay, alive, exit_code, sub_rx)) = app.terminals.subscribe(&id) else {
            return;
        };
        if !forward(b": connected\n\n".to_vec()) {
            return;
        }
        if !replay.is_empty()
            && !forward(sse(&json!({
                "type": "data",
                "b64": crate::terminals::encode_b64(&replay)
            })))
        {
            return;
        }
        if !alive {
            forward(sse(&json!({ "type": "exit", "code": exit_code })));
            return;
        }
        let mut last_write = Instant::now();
        loop {
            match sub_rx.recv_timeout(SSE_PING_POLL) {
                Ok(crate::terminals::TermChunk::Data(bytes)) => {
                    last_write = Instant::now();
                    if !forward(sse(&json!({
                        "type": "data",
                        "b64": crate::terminals::encode_b64(&bytes)
                    }))) {
                        return;
                    }
                }
                Ok(crate::terminals::TermChunk::Exit(code)) => {
                    forward(sse(&json!({ "type": "exit", "code": code })));
                    return;
                }
                Err(RecvTimeoutError::Timeout) => {
                    if ping_due(&app, last_write.elapsed()) {
                        last_write = Instant::now();
                        if !forward(sse_ping()) {
                            return;
                        }
                    }
                }
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    });
    ChanReader {
        rx,
        buf: Vec::new(),
        pos: 0,
    }
}

/// Replays persisted events, then follows; ends with `{type:"done"}` once the session is over.
pub(super) fn session_stream(app: &Arc<App>, id: &str) -> ChanReader {
    let (tx, rx) = sync_channel::<Vec<u8>>(SSE_CHANNEL_CAPACITY);
    let app = app.clone();
    let id = id.to_string();
    thread::spawn(move || {
        let forward =
            |frame: Vec<u8>| forward_frame(&app, &tx, frame, SSE_STREAM_SESSION, Some(id.as_str()));
        if !forward(b": connected\n\n".to_vec()) {
            return;
        }
        let mut cursor = crate::models::EventCursor::default();
        let mut last_write = Instant::now();
        loop {
            let running = app
                .sessions
                .get(&id)
                .map(|rec| (!rec.status.is_final(), rec));
            loop {
                let page = app.sessions.events_page(&id, &mut cursor, EVENTS_PAGE_SIZE);
                if page.is_empty() {
                    break;
                }
                for event in page {
                    last_write = Instant::now();
                    if !forward(sse(&json!({ "type": "event", "event": event }))) {
                        return;
                    }
                }
            }
            match running {
                Some((true, _)) => {
                    thread::sleep(Duration::from_millis(250));
                    if ping_due(&app, last_write.elapsed()) {
                        last_write = Instant::now();
                        if !forward(sse_ping()) {
                            return;
                        }
                    }
                }
                Some((false, rec)) => {
                    forward(sse(
                        &json!({ "type": "done", "status": rec.status, "exitCode": rec.exit_code }),
                    ));
                    return;
                }
                None => return,
            }
        }
    });
    ChanReader {
        rx,
        buf: Vec::new(),
        pos: 0,
    }
}

pub(super) fn live_sharing_cwd(app: &Arc<App>, id: &str, cwd: &str) -> bool {
    app.sessions
        .live()
        .iter()
        .any(|other| other.id != id && other.cwd == cwd)
}

pub(super) fn wait_until_stopped(app: &Arc<App>, id: &str) -> bool {
    let deadline = std::time::Instant::now() + Duration::from_millis(ckpt::MODE_WAIT_MS);
    while std::time::Instant::now() < deadline {
        if !app.sessions.get(id).is_some_and(|rec| rec.status.is_live()) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(ckpt::MODE_POLL_MS));
    }
    false
}
