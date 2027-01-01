//! Sessions, their files, git and streams, the external sessions, the terminals and the queue.

use super::*;
use crate::lenient_body::lenient_body;
use crate::models::constants::general_settings::DEFAULT_PERMISSION_MODE;
use crate::models::constants::mcp_hub::{INVALID_LIST, SESSION_MCP_EVENT};
use crate::models::constants::mcp_servers::MCP_SEGMENT;
use crate::models::constants::provider_models::PROVIDER_NOT_FOUND;
use crate::models::constants::routes::MIME_MARKDOWN;
use crate::models::constants::routes::MIME_PLAIN;
use crate::models::constants::routes::QUERY_PROJECT_ID;
use crate::models::constants::routes::QUERY_TEXT;
use crate::models::constants::session_checkpoints as ckpt;
use crate::models::constants::session_events::EVENTS_PAGE_SIZE;
use crate::models::mcp_hub_enable_input::McpHubEnableInput;
use crate::models::mcp_hub_list_input::McpHubListInput;
use crate::models::resume_request_body::ResumeBody;
use crate::models::session_model_request::SessionModelRequest;
use crate::models::terminal_input_request::TerminalInputRequest;
use crate::models::terminal_resize_request::TerminalResizeRequest;
use crate::models::upload_request::UploadRequest;
use aidp_util::paths::{path_key, path_under};

const DEFAULT_HISTORY_LIMIT: usize = 200;
const TERMINAL_NOT_FOUND: &str = "terminal not found";
const DEFAULT_TERMINAL_COLS: u16 = 100;
const DEFAULT_TERMINAL_ROWS: u16 = 30;
const DEFAULT_RESUME_PROMPT: &str = "Continue the pipeline from where it stopped.";

pub(super) const QUEUE_ENTRY_NOT_FOUND: &str = "queue entry not found";

/// The slash commands a session in `cwd` offers, with the servers of MCP configuration `config_id`.
fn slash_command_reply(
    app: &App,
    cwd: &str,
    config_id: Option<&str>,
    events: &[Value],
    provider: Option<&str>,
) -> anyhow::Result<Reply> {
    let registered_servers = app
        .sessions
        .mcp_configurations()
        .resolve(config_id)
        .ok()
        .flatten()
        .map(|c| c.servers.iter().map(|s| s.name.clone()).collect())
        .unwrap_or_default();
    let home = aidp_util::paths::home_dir();
    let local = crate::slash_commands::local_app_data();
    let hermes = crate::slash_commands::hermes_home_override();
    let sources = crate::slash_commands::SlashCommandSources {
        cwd: Path::new(cwd),
        home: home.as_deref(),
        local_app_data: local.as_deref(),
        hermes_home: hermes.as_deref(),
        registered_servers,
    };
    let items = crate::slash_commands::collect_for_provider(
        events,
        &sources,
        &app.sessions.providers_config(),
        provider,
    );
    Ok(Reply::Json(
        STATUS_OK,
        serde_json::to_value(crate::models::slash_command_list::SlashCommandList { items })?,
    ))
}

/// `GET`, `PUT` and `POST /api/sessions/:id/mcp`.
fn session_mcp(app: &Arc<App>, method: &Method, id: &str, cwd: &Path, body: Value) -> Reply {
    let store = app.sessions.mcp_hub();
    let definitions = crate::mcp_hub_catalog::definitions(Some(cwd));
    let outcome = match method {
        Method::Put => match serde_json::from_value::<McpHubListInput>(body) {
            Ok(input) => {
                crate::mcp_hub_catalog::set_session(store, id, &definitions, input.enabled)
            }
            Err(_) => return err(STATUS_BAD_REQUEST, INVALID_LIST),
        },
        Method::Post => match serde_json::from_value::<McpHubEnableInput>(body) {
            Ok(input) => crate::mcp_hub_catalog::enable(store, id, &definitions, &input.server),
            Err(_) => return err(STATUS_BAD_REQUEST, "server is required"),
        },
        _ => Ok(crate::mcp_hub_catalog::session(store, id, &definitions)),
    };
    match outcome {
        Ok(view) => {
            if *method != Method::Get {
                app.bus.emit(SESSION_MCP_EVENT, json!({ "id": id }));
            }
            Reply::Json(STATUS_OK, json!(view))
        }
        Err(error) => api_err(&error),
    }
}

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
                return Ok(api_err(anyhow!("providers config is invalid")));
            };
            let provider = crate::launch_defaults::pick(&view, qs(QUERY_PROVIDER).as_deref());
            let runner = provider.and_then(|picked| {
                app.sessions
                    .providers()
                    .into_iter()
                    .find(|p| p.id() == picked.id)
            });
            if let Some(runner) = &runner {
                if flag_param(q, QUERY_REFRESH, false) {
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
            let files = match listed_external_sessions(
                &app.sessions,
                app.vault_root.as_deref(),
                &app.state_dir,
            ) {
                Ok(files) => files,
                Err(error) => return Ok(api_err(error)),
            };
            let unified = crate::unified_sessions::merge(files, records, None);
            let projects = app.projects.list();
            let providers_list = app.sessions.providers();
            let params = crate::session_search::SearchParams {
                query: qs(QUERY_TEXT).unwrap_or_default(),
                providers: qs(QUERY_PROVIDER).into_iter().collect(),
                projects: qs(QUERY_PROJECT).into_iter().collect(),
                days: qs(ss::QUERY_DAYS).and_then(|v| v.parse::<u32>().ok()),
                roles: crate::session_search::parse_roles(qs(ss::QUERY_ROLE).as_deref()),
                limit: qn(QUERY_LIMIT, ss::DEFAULT_LIMIT),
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
            let mut records = unified_records(app, origin.as_deref(), want);
            let archived = cli_archives(app, &records);
            crate::unified_sessions::follow_cli_archives(
                &mut records,
                &archived,
                chrono::Utc::now(),
            );
            let transcripts = origin.as_deref().is_none_or(|kind| kind == ORIGIN_EXTERNAL);
            let files = if transcripts {
                match listed_external_sessions(
                    &app.sessions,
                    app.vault_root.as_deref(),
                    &app.state_dir,
                ) {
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
                let count = row["daemonId"]
                    .as_str()
                    .map_or(0, |id| app.sessions.active_subagent_count(id));
                if let Some(session) = row.get_mut("session") {
                    crate::session_activity::tag_active_subagent_count(session, count);
                }
            }
            Reply::Json(STATUS_OK, body)
        }
        (Method::Get, ["sessions"]) => {
            let want = Some(qn(QUERY_LIMIT, DEFAULT_HISTORY_LIMIT))
                .filter(|n| *n > 0)
                .unwrap_or(DEFAULT_HISTORY_LIMIT);
            let status = qs(QUERY_STATUS)
                .map(|text| {
                    SessionStatus::from_label(&text)
                        .ok_or_else(|| anyhow!("unknown session status: {text}"))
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
                    crate::session_activity::tag_active_subagent_count(
                        value,
                        app.sessions.active_subagent_count(&record.id),
                    );
                }
            }
            Reply::Json(STATUS_OK, body)
        }
        (Method::Post, ["sessions"]) => {
            let mut r = match StartRequest::from_public_body(body) {
                Ok(request) => request,
                Err(error) => return Ok(api_err(invalid_body(error))),
            };
            if r.origin.is_none() {
                r.origin = Some(Origin::new(OriginKind::Api.as_str()));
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
            Some(cwd) => slash_command_reply(app, &cwd, None, &[], None)?,
        },
        (Method::Get, ["sessions", id]) => match app.sessions.get(id) {
            Some(s) => Reply::Json(STATUS_OK, json!(s)),
            None => err(STATUS_NOT_FOUND, SESSION_NOT_FOUND),
        },
        (method, ["sessions", id, MCP_SEGMENT])
            if matches!(method, Method::Get | Method::Put | Method::Post) =>
        {
            match app.sessions.get(id) {
                None => err(STATUS_NOT_FOUND, SESSION_NOT_FOUND),
                Some(record) => session_mcp(app, &method, id, Path::new(&record.cwd), body),
            }
        }
        (Method::Get, ["sessions", id, "events"]) => {
            if app.sessions.get(id).is_none() {
                err(STATUS_NOT_FOUND, SESSION_NOT_FOUND)
            } else {
                Reply::Json(STATUS_OK, json!(app.sessions.events(id)))
            }
        }
        (Method::Get, ["sessions", id, "commands"]) => match app.sessions.get(id) {
            None => err(STATUS_NOT_FOUND, SESSION_NOT_FOUND),
            Some(rec) => slash_command_reply(
                app,
                &rec.cwd,
                rec.mcp_config_id.as_deref(),
                &app.sessions.events(id),
                rec.provider.as_deref(),
            )?,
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
                let req: crate::models::set_mode_request::SetModeRequest = match parse_body(body) {
                    Ok(request) => request,
                    Err(error) => return Ok(api_err(error)),
                };
                let target = match req.mode.trim() {
                    "plan" => aidp_agents::PermissionMode::Plan,
                    "build" => aidp_agents::PermissionMode::AcceptEdits,
                    other => match aidp_agents::PermissionMode::parse(other) {
                        Some(mode) => mode,
                        None => return Ok(err(STATUS_BAD_REQUEST, "mode attendu : plan ou build")),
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
                    return Ok(err(
                        STATUS_CONFLICT,
                        "Mode Plan non disponible pour ce fournisseur.",
                    ));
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
                    return Ok(err(STATUS_CONFLICT, "Impossible de changer de mode en cours de session : aucun identifiant de reprise fournisseur disponible."));
                }
                let prompt = custom_prompt.unwrap_or_else(|| {
                    if target == aidp_agents::PermissionMode::Plan {
                        ckpt::MODE_PROMPT_PLAN.to_string()
                    } else {
                        ckpt::MODE_PROMPT_BUILD.to_string()
                    }
                });
                let change = StartRequest {
                    permission_mode: Some(target.as_wire_str().to_string()),
                    follow_up: Some(prompt),
                    ..Default::default()
                };
                match app.sessions.relaunch(id, change) {
                    Ok(_) => Reply::Json(
                        STATUS_OK,
                        serde_json::to_value(aidp_api_types::SetModeResponse {
                            session_id: id.to_string(),
                            permission_mode: target.as_wire_str().to_string(),
                            switched: true,
                            note: Some(
                                if target == aidp_agents::PermissionMode::Plan {
                                    "Session reprise en mode Plan."
                                } else {
                                    "Session reprise en mode Build."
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
                let asked: SessionModelRequest = lenient_body(&body);
                let pick = |value: Option<String>| {
                    value
                        .map(|value| value.trim().to_string())
                        .filter(|value| !value.is_empty())
                };
                let (model, effort) = (pick(asked.model), pick(asked.effort));
                if model.is_none() && effort.is_none() {
                    return Ok(err(STATUS_BAD_REQUEST, "model or effort required"));
                }
                let switched = rec.status.is_live() && rec.session_id_for_resume().is_some();
                let changed = if switched {
                    let change = StartRequest {
                        model,
                        effort,
                        follow_up: (rec.status != SessionStatus::Idle)
                            .then(|| ckpt::MODEL_PROMPT.to_string()),
                        ..Default::default()
                    };
                    app.sessions.relaunch(id, change).map(|_| ())
                } else {
                    app.sessions.set_model(id, model, effort)
                };
                if let Err(error) = changed {
                    return Ok(api_err(error));
                }
                let rec = app.sessions.get(id).unwrap_or(rec);
                Reply::Json(
                    STATUS_OK,
                    json!({ "sessionId": id, "model": rec.model, "effort": rec.effort, "restarted": switched }),
                )
            }
        },
        (Method::Post, ["sessions", id, "files"]) => {
            let upload: UploadRequest = lenient_body(&body);
            let (name, data) = (upload.filename.as_str(), upload.data_base64.as_str());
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
                let path = qs("path").unwrap_or_default();
                match app.sessions.subagent_transcript(&path) {
                    Some(text) => Reply::Json(STATUS_OK, json!({ "text": text })),
                    None => err(STATUS_NOT_FOUND, "transcript not found"),
                }
            }
        }
        (Method::Get, ["sessions", id, "subagent-usage"]) => match app.sessions.get(id) {
            None => err(STATUS_NOT_FOUND, SESSION_NOT_FOUND),
            Some(rec) => {
                let rows = rec
                    .session_id_for_resume()
                    .zip(rec.provider.as_deref())
                    .map(|(parent, provider)| app.sessions.subagent_usages(provider, &parent))
                    .unwrap_or_default();
                Reply::Json(STATUS_OK, serde_json::to_value(rows)?)
            }
        },
        (Method::Post, ["sessions", id, "fork"]) => match app.sessions.get(id) {
            None => err(STATUS_NOT_FOUND, SESSION_NOT_FOUND),
            Some(rec) => {
                let req: crate::models::fork_session_request::ForkSessionRequest =
                    match parse_body(body) {
                        Ok(request) => request,
                        Err(error) => return Ok(api_err(error)),
                    };
                let supports_fork = app
                    .sessions
                    .provider_capabilities(rec.provider.as_deref())
                    .is_some_and(|c| c.fork);
                if !supports_fork {
                    return Ok(err(
                        STATUS_CONFLICT,
                        "Bifurcation non disponible pour ce fournisseur.",
                    ));
                }
                if rec.session_id_for_resume().is_none() {
                    return Ok(err(
                        STATUS_CONFLICT,
                        "Identifiant de session fournisseur absent pour bifurquer.",
                    ));
                }
                if rec.status.is_live() || live_sharing_cwd(app, id, &rec.cwd) {
                    return Ok(err(STATUS_CONFLICT, "La session source est active dans ce dossier : terminez-la avant de bifurquer."));
                }
                let prompt = req
                    .prompt
                    .filter(|p| !p.trim().is_empty())
                    .unwrap_or_else(|| match req.turn {
                        Some(turn) => format!("Bifurcation demandée depuis le tour {turn}. Continue à partir de ce contexte."),
                        None => ckpt::FORK_PROMPT_DEFAULT.to_string(),
                    });
                let base_title = rec.display_title(None).unwrap_or(&rec.id);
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
                    origin: Some(Origin::new(OriginKind::Ui.as_str())),
                    auto_close: Some(false),
                    title: Some(format!("{base_title} {}", ckpt::FORK_TITLE_SUFFIX)),
                    provider: rec.provider.clone(),
                    limits: crate::models::mcp_launch_limits::McpLaunchLimits {
                        mcp_config_id: rec.mcp_config_id.clone(),
                        ..Default::default()
                    },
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
                    crate::models::rewind_state::RewindState {
                        in_git_repo: root.is_some(),
                        is_worktree,
                        is_live: rec.status.is_live(),
                    },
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
                let req: crate::models::rewind_request::RewindRequest = match parse_body(body) {
                    Ok(request) => request,
                    Err(error) => return Ok(api_err(error)),
                };
                let cwd = std::path::Path::new(&rec.cwd);
                let (is_worktree, root) = crate::changes::worktree_info(cwd);
                if let Err(reason) = crate::session_checkpoints::rewind_guard(
                    crate::models::rewind_state::RewindState {
                        in_git_repo: root.is_some(),
                        is_worktree,
                        is_live: rec.status.is_live(),
                    },
                ) {
                    return Ok(err(STATUS_CONFLICT, reason));
                }
                if live_sharing_cwd(app, id, &rec.cwd) {
                    return Ok(err(STATUS_CONFLICT, "Une autre session active partage ce dossier : terminez-la avant de rembobiner ou bifurquer."));
                }
                let checkpoints = crate::session_checkpoints::list_checkpoints(cwd, id);
                let Some(ckpt_found) = checkpoints.into_iter().find(|c| c.turn == req.turn) else {
                    return Ok(err(STATUS_NOT_FOUND, "checkpoint introuvable pour ce tour"));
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
                let (conversation_rewound, note) = match req.mode {
                    aidp_api_types::RewindMode::CodeOnly => (false, None),
                    aidp_api_types::RewindMode::CodeAndConversation => {
                        if app.sessions.can_fork(&rec) {
                            let change = StartRequest {
                                follow_up: Some(format!(
                                    "{} {}.",
                                    ckpt::REWIND_FORK_PROMPT_PREFIX,
                                    req.turn
                                )),
                                fork_session: true,
                                auto_close: Some(false),
                                ..Default::default()
                            };
                            match app.sessions.relaunch(id, change) {
                                Ok(_) => (true, Some("Fichiers restaurés, la session continue (limite de Claude : il garde tout l'historique, sans troncature au tour exact).".to_string())),
                                Err(error) => return Ok(api_err(error)),
                            }
                        } else {
                            (false, Some("Fichiers restaurés. Conversation non rembobinée : ce fournisseur ne supporte pas le retour conversationnel à un tour antérieur.".to_string()))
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
            Some(md) => Reply::Text(STATUS_OK, md, MIME_MARKDOWN),
            None => err(STATUS_NOT_FOUND, SESSION_NOT_FOUND),
        },
        (Method::Get, ["sessions", id, "changes"]) => match app.sessions.get(id) {
            None => err(STATUS_NOT_FOUND, SESSION_NOT_FOUND),
            Some(rec) => {
                let cwd = std::path::Path::new(&rec.cwd);
                if let Some(f) = qs("file") {
                    let base = rec.start_sha.as_deref().unwrap_or("");
                    match crate::changes::file_diff(cwd, base, &f) {
                        Some(diff) => Reply::Text(STATUS_OK, diff, MIME_PLAIN),
                        None => err(STATUS_NOT_FOUND, "no diff for that file"),
                    }
                } else {
                    let want_pr = flag_param(q, "pr", true);
                    let body = crate::changes::build_response(
                        cwd,
                        &rec.id,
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
                let scope = crate::models::enums::diff_scope::DiffScope::from_query(&scope);
                let diff = crate::changes::build_scoped_diff(cwd, rec.start_sha.as_deref(), scope);
                Reply::Json(STATUS_OK, serde_json::to_value(diff)?)
            }
        },
        (Method::Post, ["sessions", id, "git", op @ ("stage" | "unstage" | "revert")]) => match app
            .sessions
            .get(id)
        {
            None => err(STATUS_NOT_FOUND, SESSION_NOT_FOUND),
            Some(rec) => {
                match parse_body::<crate::models::git_path_request::GitPathRequest>(body) {
                    Err(error) => api_err(error),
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
                match parse_body::<crate::models::git_commit_request::GitCommitRequest>(body) {
                    Err(error) => api_err(error),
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
                    &app.sessions
                        .live_events(id)
                        .unwrap_or_else(|| app.sessions.events(id)),
                    &|| app.sessions.model_map(),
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
                let download = flag_param(
                    q,
                    crate::models::constants::session_media::QUERY_DOWNLOAD,
                    false,
                );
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
                    Ok(text) => Reply::Text(STATUS_OK, text, MIME_PLAIN),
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
                let refresh = flag_param(q, QUERY_REFRESH, false);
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
                let refresh = flag_param(q, QUERY_REFRESH, false);
                let git = crate::prs::session_git(
                    &app.pr_status,
                    std::path::Path::new(&rec.cwd),
                    refresh,
                );
                Reply::Json(STATUS_OK, serde_json::to_value(git)?)
            }
        },
        (Method::Delete, ["sessions", id]) => match app.sessions.delete(id) {
            Ok(true) => ok(),
            Ok(false) => err(STATUS_NOT_FOUND, SESSION_NOT_FOUND),
            Err(message) => err(STATUS_CONFLICT, message),
        },
        (Method::Get, ["sessions", id, "run"]) => match app.sessions.get(id) {
            None => err(STATUS_NOT_FOUND, SESSION_NOT_FOUND),
            Some(rec) => {
                match crate::runs::for_session_with_run_id(crate::models::run_lookup::RunLookup {
                    session_id: &rec.id,
                    cwd: &rec.cwd,
                    started_at: &rec.started_at,
                    workflow_run_id: rec.workflow_run_id.as_deref(),
                }) {
                    Some(payload) => Reply::Json(STATUS_OK, payload),
                    None => err(STATUS_NOT_FOUND, "no vault run linked to this session"),
                }
            }
        },

        (Method::Get, ["remote-sessions"]) => {
            Reply::Json(STATUS_OK, json!(app.remote_sessions.list()))
        }
        (Method::Post, ["remote-sessions"]) => {
            let request: crate::models::remote_session_request::RemoteSessionRequest =
                match parse_body(body) {
                    Ok(request) => request,
                    Err(error) => return Ok(api_err(error)),
                };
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
                err(STATUS_NOT_FOUND, "remote session not found")
            }
        }
        (Method::Get, ["terminals"]) => {
            Reply::Json(STATUS_OK, json!({ "items": app.terminals.list() }))
        }
        (Method::Post, ["terminals"]) => {
            let mut req: crate::terminals::StartTerminalRequest = match parse_body(body) {
                Ok(request) => request,
                Err(error) => return Ok(api_err(error)),
            };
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
                err(STATUS_NOT_FOUND, TERMINAL_NOT_FOUND)
            } else {
                Reply::Stream(Box::new(terminal_stream(app, id)))
            }
        }
        (Method::Post, ["terminals", id, "input"]) => {
            let input: TerminalInputRequest = lenient_body(&body);
            let bytes = if let Some(b64) = input.b64 {
                crate::terminals::decode_b64(&b64).map_err(|_| anyhow!("invalid base64"))?
            } else if let Some(text) = input.text {
                text.into_bytes()
            } else {
                return Err(anyhow!("b64 or text is required"));
            };
            match app.terminals.write_input(id, &bytes) {
                Ok(()) => ok(),
                Err(msg) => err(STATUS_NOT_FOUND, msg),
            }
        }
        (Method::Post, ["terminals", id, "resize"]) => {
            let size: TerminalResizeRequest = lenient_body(&body);
            let cols = size.cols.unwrap_or(DEFAULT_TERMINAL_COLS);
            let rows = size.rows.unwrap_or(DEFAULT_TERMINAL_ROWS);
            match app.terminals.resize(id, cols, rows) {
                Ok(()) => ok(),
                Err(msg) => err(STATUS_NOT_FOUND, msg),
            }
        }
        (Method::Delete, ["terminals", id]) => {
            if app.terminals.close(id) {
                ok()
            } else {
                err(STATUS_NOT_FOUND, TERMINAL_NOT_FOUND)
            }
        }
        (
            Method::Get,
            [crate::routes::EXTERNAL_SESSIONS_SEGMENT] | [crate::routes::CLAUDE_SESSIONS_SEGMENT],
        ) => list_all_claude_sessions(&app.sessions, app.vault_root.as_deref(), &app.state_dir),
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
                None => err(STATUS_NOT_FOUND, PROVIDER_NOT_FOUND),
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
    let cwd = path_key(cwd);
    !cwd.split('/').any(|part| part == "..")
        && projects.iter().any(|project| {
            let root = path_key(&project.path);
            !root.is_empty() && path_under(&cwd, &root).is_some()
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
                || !crate::session_visibility::hidden_session_cwd(
                    &record.cwd,
                    app.vault_root.as_deref(),
                )
        });
        if found.len() >= want || fetched < fetch {
            found.truncate(want);
            return found;
        }
        fetch = fetch.saturating_mul(2);
    }
}

/// Whether the CLI of each of `records` archived it, by CLI session id; each provider is asked once.
fn cli_archives(app: &App, records: &[SessionRecord]) -> HashMap<String, bool> {
    let mut archived = HashMap::new();
    for provider in app.sessions.providers() {
        let ids: Vec<String> = records
            .iter()
            .filter(|record| record.provider.as_deref() == Some(provider.id()))
            .filter_map(SessionRecord::session_id_for_resume)
            .collect();
        if !ids.is_empty() {
            archived.extend(provider.archived_sessions(&ids));
        }
    }
    archived
}

/// The statuses of a session with a process, as `SessionStatus` defines them.
pub(super) fn live_statuses() -> impl Iterator<Item = SessionStatus> {
    SessionStatus::ALL
        .into_iter()
        .filter(|status| status.is_live())
}

/// The daemon rows of the merged list: the `want` last active chats, as many workflow sessions whose
/// ticket is not merged yet (see `open_ticket_since`), plus every live session of the asked origins.
pub(super) fn unified_records(app: &App, origin: Option<&str>, want: usize) -> Vec<SessionRecord> {
    let origins = crate::unified_sessions::daemon_origins(origin);
    let live: Vec<_> = live_statuses()
        .map(|status| crate::models::SessionQuery {
            status: Some(status),
            origins: Some(origins.clone()),
            ..Default::default()
        })
        .collect();
    let (workflows, chats) = crate::unified_sessions::split_workflows(origins);
    let since = crate::unified_sessions::idle_limit(chrono::Utc::now());
    let recent = [(chats, None), (workflows, Some(since))]
        .into_iter()
        .filter(|(kinds, _)| !kinds.is_empty())
        .map(|(kinds, open_ticket_since)| crate::models::SessionQuery {
            origins: Some(kinds),
            open_ticket_since,
            by_activity: true,
            ..Default::default()
        });
    let mut records: Vec<SessionRecord> = Vec::new();
    for query in recent.chain(live) {
        for record in visible_sessions(app, &query, want) {
            if !records.iter().any(|known| known.id == record.id) {
                records.push(record);
            }
        }
    }
    records
}

/// The sessions `list` reads from every registered provider, each under the provider that owns it.
pub(super) fn external_sessions<T>(
    sessions: &SessionManager,
    state_dir: &Path,
    list: impl Fn(&dyn aidp_agents::AgentProvider, &[aidp_agents::OwnedSession]) -> Vec<T>,
    id_of: impl Fn(&T) -> &str,
) -> Result<Vec<(String, T)>, ApiError> {
    if aidp_util::paths::home_dir().is_none() {
        return Err(ApiError {
            status: ApiStatus::Config,
            message: HOME_NOT_FOUND.to_string(),
        });
    }
    let providers = sessions.providers();
    let rows = provider_rows(&providers, state_dir);
    let listed: Vec<_> = providers
        .iter()
        .zip(&rows)
        .flat_map(|(provider, (_, owned))| {
            list(provider.as_ref(), owned)
                .into_iter()
                .map(|session| (provider.id().to_string(), session))
        })
        .collect();
    Ok(crate::owned_sessions::keep_owners(
        listed,
        id_of,
        &crate::owned_sessions::owner_pairs(&rows),
    ))
}

/// Every interactive session the registered providers stored on this machine, per provider newest first.
pub(super) fn listed_external_sessions(
    sessions: &SessionManager,
    vault: Option<&Path>,
    state_dir: &Path,
) -> Result<Vec<(String, aidp_agents::ExternalSessionSummary)>, ApiError> {
    let mut listed = external_sessions(
        sessions,
        state_dir,
        |provider, owned| provider.list_all_external_sessions(owned),
        |session| session.id.as_str(),
    )?;
    listed.retain(|(_, session)| {
        session.cwd.is_empty()
            || !crate::session_visibility::hidden_session_cwd(&session.cwd, vault)
    });
    Ok(listed)
}

pub(super) fn list_all_claude_sessions(
    sessions: &SessionManager,
    vault: Option<&Path>,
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
    let base =
        crate::workspace_resolver::image_base_roots(&project_paths, app.vault_root.as_deref());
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
    let owner = app.clone();
    let id = id.to_string();
    sse_reader(app, "terminal", Some(id.clone()), move |sink| {
        let Some((replay, alive, exit_code, sub_rx)) = owner.terminals.subscribe(&id) else {
            return;
        };
        if !sink.connected() {
            return;
        }
        if !replay.is_empty()
            && !sink.send(sse(&json!({
                "type": "data",
                "b64": crate::terminals::encode_b64(&replay)
            })))
        {
            return;
        }
        if !alive {
            sink.send(sse(&json!({ "type": "exit", "code": exit_code })));
            return;
        }
        loop {
            match sub_rx.recv_timeout(SSE_PING_POLL) {
                Ok(crate::terminals::TermChunk::Data(bytes)) => {
                    if !sink.send(sse(&json!({
                        "type": "data",
                        "b64": crate::terminals::encode_b64(&bytes)
                    }))) {
                        return;
                    }
                }
                Ok(crate::terminals::TermChunk::Exit(code)) => {
                    sink.send(sse(&json!({ "type": "exit", "code": code })));
                    return;
                }
                Err(RecvTimeoutError::Timeout) => {
                    if !sink.keep_alive() {
                        return;
                    }
                }
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    })
}

/// Replays persisted events, then follows; ends with `{type:"done"}` once the session is over.
pub(super) fn session_stream(app: &Arc<App>, id: &str) -> ChanReader {
    let owner = app.clone();
    let id = id.to_string();
    sse_reader(app, "session", Some(id.clone()), move |sink| {
        if !sink.connected() {
            return;
        }
        let mut cursor = crate::models::EventCursor::default();
        loop {
            let running = owner.sessions.get(&id).map(|rec| {
                let open = !rec.status.is_final() || owner.sessions.is_relaunching(&id);
                (open, rec)
            });
            loop {
                let page = owner
                    .sessions
                    .events_page(&id, &mut cursor, EVENTS_PAGE_SIZE);
                if page.is_empty() {
                    break;
                }
                for event in page {
                    if !sink.send(sse(&json!({ "type": "event", "event": event }))) {
                        return;
                    }
                }
            }
            match running {
                Some((true, _)) => {
                    thread::sleep(SSE_SESSION_POLL);
                    if !sink.keep_alive() {
                        return;
                    }
                }
                Some((false, rec)) => {
                    sink.send(sse(
                        &json!({ "type": "done", "status": rec.status, "exitCode": rec.exit_code }),
                    ));
                    return;
                }
                None => return,
            }
        }
    })
}

pub(super) fn live_sharing_cwd(app: &Arc<App>, id: &str, cwd: &str) -> bool {
    shares_cwd(&app.sessions.live(), id, cwd)
}

/// True when a session of `records` other than `id` works in the folder `cwd`, however spelled.
pub(super) fn shares_cwd(records: &[SessionRecord], id: &str, cwd: &str) -> bool {
    records
        .iter()
        .any(|other| other.id != id && aidp_util::paths::same_path(&other.cwd, cwd))
}

/// Continues a conversation under its own id; a pipeline or workflow session continues in a new chat.
fn resume(app: &Arc<App>, id: &str, body: &Value) -> Reply {
    let Some(parent) = app.sessions.get(id) else {
        return err(STATUS_NOT_FOUND, SESSION_NOT_FOUND);
    };
    if parent.engine == ENGINE_PROMPT && !parent.is_automatic() {
        if !parent.status.is_final() {
            let reason = crate::models::constants::session_resume::RELAUNCH_NOT_ENDED;
            return err(STATUS_CONFLICT, reason);
        }
        let asked: ResumeBody = lenient_body(body);
        let change = StartRequest {
            follow_up: asked.prompt.filter(|prompt| !prompt.trim().is_empty()),
            permission_mode: asked.permission_mode,
            max_budget_usd: asked.max_budget_usd,
            auto_close: asked.auto_close,
            ..Default::default()
        };
        return match app.sessions.relaunch(id, change) {
            Ok(record) => Reply::Json(STATUS_OK, json!(record)),
            Err(e) => api_err(e),
        };
    }
    match app.sessions.start(resume_request(parent, body)) {
        Ok(l) => Reply::Json(STATUS_OK, l.to_json()),
        Err(e) => api_err(e),
    }
}

/// The launch that resumes `parent` in the folder it worked in, for the same ticket.
pub(super) fn resume_request(parent: SessionRecord, body: &Value) -> StartRequest {
    let asked: ResumeBody = lenient_body(body);
    let prompt = asked
        .prompt
        .filter(|p| !p.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_RESUME_PROMPT.to_string());
    let mut origin = asked
        .origin
        .unwrap_or_else(|| Origin::new(OriginKind::Api.as_str()));
    origin.r#ref = Some(parent.id.clone());
    origin.label = Some(
        format!("resume {}", parent.template_id.clone().unwrap_or_default())
            .trim()
            .to_string(),
    );
    let auto_close = asked
        .auto_close
        .unwrap_or(origin.kind != OriginKind::Ui.as_str());
    StartRequest {
        project_id: parent.project_id.clone(),
        engine: Some(ENGINE_PROMPT.to_string()),
        prompt: Some(prompt),
        permission_mode: Some(
            asked
                .permission_mode
                .unwrap_or(parent.permission_mode.clone()),
        ),
        model: parent.model.clone(),
        max_budget_usd: asked.max_budget_usd.or(parent.max_budget_usd),
        target: parent.target,
        title: asked.title,
        workspace: Some(crate::models::WorkspaceRequest {
            kind: crate::models::enums::WorkspaceKind::Path,
            ticket: None,
            name: None,
            path: Some(parent.cwd),
        }),
        resume_from: Some(parent.id),
        origin: Some(origin),
        auto_close: Some(auto_close),
        ..Default::default()
    }
}
