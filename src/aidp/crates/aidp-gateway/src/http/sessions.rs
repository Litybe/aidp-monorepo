//! The session routes, their listings and streams, the external sessions and the queue.

use super::session_control::{
    fork_session, list_checkpoints, resume, rewind_session, set_mode, set_model,
};
use super::session_files::{
    git_commit, git_paths_operation, list_workspace_files, session_changes, session_diff,
    session_elements, session_file, session_file_text, session_git, session_pr, upload_file,
};
use super::terminals::{
    close_terminal, open_terminal_stream, resize_terminal, start_remote_session, start_terminal,
    stop_remote_session, write_terminal_input,
};
use super::*;
use crate::lenient_body::lenient_body;
use crate::models::constants::mcp_hub::INVALID_LIST;
use crate::models::constants::mcp_servers::MCP_SEGMENT;
use crate::models::constants::provider_models::PROVIDER_NOT_FOUND;
use crate::models::constants::routes::MIME_MARKDOWN;
use crate::models::constants::routes::QUERY_PROJECT_ID;
use crate::models::constants::routes::QUERY_TEXT;
use crate::models::mcp_hub_enable_input::McpHubEnableInput;
use crate::models::mcp_hub_list_input::McpHubListInput;
use crate::models::resume_request_body::ResumeBody;
use aidp_gateway_base::models::constants::general_settings::DEFAULT_PERMISSION_MODE;
use aidp_gateway_base::models::constants::session_events::EVENTS_PAGE_SIZE;
use aidp_util::paths::{path_key, path_under};

const DEFAULT_HISTORY_LIMIT: usize = 200;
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
                app.bus.emit("session.mcp", json!({ "id": id }));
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
    Ok(match (method.clone(), segs) {
        (Method::Get, ["sessions", "launch-defaults"]) => launch_defaults(app, q)?,
        (Method::Get, ["sessions", "search"]) => search_sessions(app, q)?,
        (Method::Get, ["sessions", "unified"]) => unified_sessions(app, q)?,
        (Method::Get, ["sessions"]) => list_sessions(app, q)?,
        (Method::Post, ["sessions"]) => start_session(app, body)?,
        (Method::Get, ["sessions", "commands"]) => commands_in_cwd(app, q)?,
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
        (Method::Get, ["sessions", id, "events"]) => session_events(app, id),
        (Method::Get, ["sessions", id, "commands"]) => session_commands(app, id)?,
        (Method::Get, ["sessions", id, "stream"]) => open_session_stream(app, id),
        (Method::Post, ["sessions", id, "resume"]) => resume(app, id, &body),
        (Method::Post, ["sessions", id, "mode"]) => set_mode(app, id, body)?,
        (Method::Post, ["sessions", id, "model"]) => set_model(app, id, body)?,
        (Method::Post, ["sessions", id, "files"]) => upload_file(app, id, body)?,
        (Method::Get, ["sessions", id, "subagent-transcript"]) => subagent_transcript(app, id, q),
        (Method::Get, ["sessions", id, "subagent-usage"]) => subagent_usage(app, id)?,
        (Method::Post, ["sessions", id, "fork"]) => fork_session(app, id, body)?,
        (Method::Get, ["sessions", id, "checkpoints"]) => list_checkpoints(app, id)?,
        (Method::Post, ["sessions", id, "rewind"]) => rewind_session(app, id, body)?,
        (Method::Patch, ["sessions", id]) => match app.sessions.patch(id, &body) {
            Some(s) => Reply::Json(STATUS_OK, json!(s)),
            None => err(STATUS_NOT_FOUND, SESSION_NOT_FOUND),
        },
        (Method::Get, ["sessions", id, "export.md"]) => match app.sessions.export_markdown(id) {
            Some(md) => Reply::Text(STATUS_OK, md, MIME_MARKDOWN),
            None => err(STATUS_NOT_FOUND, SESSION_NOT_FOUND),
        },
        (Method::Get, ["sessions", id, "changes"]) => session_changes(app, id, q),
        (Method::Get, ["sessions", id, "diff"]) => session_diff(app, id, q)?,
        (Method::Post, ["sessions", id, "git", op @ ("stage" | "unstage" | "revert")]) => {
            git_paths_operation(app, id, op, body)
        }
        (Method::Post, ["sessions", id, "git", "commit"]) => git_commit(app, id, body)?,
        (Method::Get, ["sessions", id, "activity"]) => session_activity(app, id)?,
        (Method::Get, ["sessions", id, "files", "list"]) => list_workspace_files(app, id, q)?,
        (Method::Get, ["sessions", id, "files"]) => session_file(app, id, q),
        (Method::Get, ["sessions", id, "files", "text"]) => session_file_text(app, id, q),
        (Method::Get, ["sessions", id, "elements"]) => session_elements(app, id)?,
        (Method::Get, ["sessions", id, "pr"]) => session_pr(app, id, q)?,
        (Method::Get, ["sessions", id, "git"]) => session_git(app, id, q)?,
        (Method::Delete, ["sessions", id]) => match app.sessions.delete(id) {
            Ok(true) => ok(),
            Ok(false) => err(STATUS_NOT_FOUND, SESSION_NOT_FOUND),
            Err(message) => err(STATUS_CONFLICT, message),
        },
        (Method::Get, ["sessions", id, "run"]) => session_run(app, id),

        (Method::Get, ["remote-sessions"]) => {
            Reply::Json(STATUS_OK, json!(app.remote_sessions.list()))
        }
        (Method::Post, ["remote-sessions"]) => start_remote_session(app, body)?,
        (Method::Delete, ["remote-sessions", id]) => stop_remote_session(app, id),
        (Method::Get, ["terminals"]) => {
            Reply::Json(STATUS_OK, json!({ "items": app.terminals.list() }))
        }
        (Method::Post, ["terminals"]) => start_terminal(app, body)?,
        (Method::Get, ["terminals", id, "stream"]) => open_terminal_stream(app, id),
        (Method::Post, ["terminals", id, "input"]) => write_terminal_input(app, id, body)?,
        (Method::Post, ["terminals", id, "resize"]) => resize_terminal(app, id, body),
        (Method::Delete, ["terminals", id]) => close_terminal(app, id),
        (
            Method::Get,
            [aidp_gateway_base::routes::EXTERNAL_SESSIONS_SEGMENT]
            | [aidp_gateway_base::routes::CLAUDE_SESSIONS_SEGMENT],
        ) => list_all_claude_sessions(&app.sessions, app.vault_root.as_deref(), &app.state_dir),
        (Method::Get, ["provider-sessions", provider, id, "history"]) => {
            provider_session_history(app, provider, id, q)?
        }
        (Method::Get, ["queue"]) => Reply::Json(
            STATUS_OK,
            json!(app.sessions.queue_list(qs(QUERY_PROJECT_ID).as_deref())),
        ),
        (Method::Post, ["queue", id, "promote"]) => match app.sessions.queue_promote(id) {
            Some(v) => Reply::Json(STATUS_OK, v),
            None => err(STATUS_NOT_FOUND, QUEUE_ENTRY_NOT_FOUND),
        },
        (Method::Post, ["queue", id, "cancel"]) => cancel_queued(app, id),

        _ => err(STATUS_NOT_FOUND, ROUTE_NOT_FOUND),
    })
}

fn launch_defaults(app: &Arc<App>, q: &HashMap<String, String>) -> anyhow::Result<Reply> {
    let Some(view) = crate::provider_settings::current_view(app) else {
        return Ok(api_err(anyhow!("providers config is invalid")));
    };
    let provider = crate::launch_defaults::pick(&view, text_param(q, QUERY_PROVIDER).as_deref());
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
    let mode = aidp_gateway_sessions::general_settings::stored()["sessions"]
        ["default_permission_mode"]
        .as_str()
        .unwrap_or(DEFAULT_PERMISSION_MODE)
        .to_string();
    Ok(Reply::Json(
        STATUS_OK,
        json!(crate::launch_defaults::resolve(
            &view, provider, models, &mode
        )),
    ))
}

fn search_sessions(app: &Arc<App>, q: &HashMap<String, String>) -> anyhow::Result<Reply> {
    use crate::models::constants::session_search as ss;
    let records = unified_records(app, None, 200);
    let files =
        match listed_external_sessions(&app.sessions, app.vault_root.as_deref(), &app.state_dir) {
            Ok(files) => files,
            Err(error) => return Ok(api_err(error)),
        };
    let unified = crate::unified_sessions::merge(files, records, None);
    let projects = app.projects.list();
    let providers_list = app.sessions.providers();
    let params = crate::session_search::SearchParams {
        query: text_param(q, QUERY_TEXT).unwrap_or_default(),
        providers: text_param(q, QUERY_PROVIDER).into_iter().collect(),
        projects: text_param(q, QUERY_PROJECT).into_iter().collect(),
        days: text_param(q, "days").and_then(|v| v.parse::<u32>().ok()),
        roles: crate::session_search::parse_roles(text_param(q, "role").as_deref()),
        limit: number_param(q, QUERY_LIMIT, ss::DEFAULT_LIMIT),
        offset: number_param(q, "offset", 0),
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
    Ok(Reply::Json(STATUS_OK, json!(response)))
}

fn unified_sessions(app: &Arc<App>, q: &HashMap<String, String>) -> anyhow::Result<Reply> {
    let want = Some(number_param(q, QUERY_LIMIT, DEFAULT_LIMIT))
        .filter(|n| *n > 0)
        .unwrap_or(DEFAULT_LIMIT);
    let origin = text_param(q, "origin");
    let mut records = unified_records(app, origin.as_deref(), want);
    let archived = cli_archives(app, &records);
    crate::unified_sessions::follow_cli_archives(&mut records, &archived, chrono::Utc::now());
    let transcripts = origin.as_deref().is_none_or(|kind| kind == ORIGIN_EXTERNAL);
    let files = if transcripts {
        match listed_external_sessions(&app.sessions, app.vault_root.as_deref(), &app.state_dir) {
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
            aidp_gateway_sessions::session_activity::tag_active_subagent_count(session, count);
        }
    }
    Ok(Reply::Json(STATUS_OK, body))
}

fn list_sessions(app: &Arc<App>, q: &HashMap<String, String>) -> anyhow::Result<Reply> {
    let want = Some(number_param(q, QUERY_LIMIT, DEFAULT_HISTORY_LIMIT))
        .filter(|n| *n > 0)
        .unwrap_or(DEFAULT_HISTORY_LIMIT);
    let status = text_param(q, QUERY_STATUS)
        .map(|text| {
            SessionStatus::from_label(&text)
                .ok_or_else(|| anyhow!("unknown session status: {text}"))
        })
        .transpose()?;
    let query = aidp_gateway_base::models::session_query::SessionQuery {
        status,
        project_id: text_param(q, QUERY_PROJECT_ID),
        text: text_param(q, QUERY_TEXT),
        ..Default::default()
    };
    let found = visible_sessions(app, &query, want);
    let mut body = json!(found);
    for (value, record) in body.as_array_mut().into_iter().flatten().zip(&found) {
        if record.status.is_live() {
            aidp_gateway_sessions::session_activity::tag_active_subagent_count(
                value,
                app.sessions.active_subagent_count(&record.id),
            );
        }
    }
    Ok(Reply::Json(STATUS_OK, body))
}

fn start_session(app: &Arc<App>, body: Value) -> anyhow::Result<Reply> {
    let mut r = match StartRequest::from_public_body(body) {
        Ok(request) => request,
        Err(error) => return Ok(api_err(invalid_body(error))),
    };
    if r.origin.is_none() {
        r.origin = Some(Origin::new(OriginKind::Api.as_str()));
    }
    r.auto_approve_gates = sanitize_auto_approve_gates(r.auto_approve_gates);
    Ok(match app.launcher.launch(r, false) {
        Ok(launched) => launched_reply(launched),
        Err(e) => api_err(e),
    })
}

fn commands_in_cwd(app: &Arc<App>, q: &HashMap<String, String>) -> anyhow::Result<Reply> {
    Ok(match text_param(q, "cwd") {
        None => err(
            STATUS_BAD_REQUEST,
            crate::models::constants::slash_commands::CWD_REQUIRED,
        ),
        Some(cwd) => slash_command_reply(app, &cwd, None, &[], None)?,
    })
}

fn session_events(app: &Arc<App>, id: &str) -> Reply {
    if app.sessions.get(id).is_none() {
        err(STATUS_NOT_FOUND, SESSION_NOT_FOUND)
    } else {
        Reply::Json(STATUS_OK, json!(app.sessions.events(id)))
    }
}

fn session_commands(app: &Arc<App>, id: &str) -> anyhow::Result<Reply> {
    Ok(match app.sessions.get(id) {
        None => err(STATUS_NOT_FOUND, SESSION_NOT_FOUND),
        Some(rec) => slash_command_reply(
            app,
            &rec.cwd,
            rec.mcp_config_id.as_deref(),
            &app.sessions.events(id),
            rec.provider.as_deref(),
        )?,
    })
}

fn open_session_stream(app: &Arc<App>, id: &str) -> Reply {
    if app.sessions.get(id).is_none() {
        err(STATUS_NOT_FOUND, SESSION_NOT_FOUND)
    } else {
        Reply::Stream(Box::new(session_stream(app, id)))
    }
}

fn subagent_transcript(app: &Arc<App>, id: &str, q: &HashMap<String, String>) -> Reply {
    if app.sessions.get(id).is_none() {
        err(STATUS_NOT_FOUND, SESSION_NOT_FOUND)
    } else {
        let path = text_param(q, "path").unwrap_or_default();
        match app.sessions.subagent_transcript(&path) {
            Some(text) => Reply::Json(STATUS_OK, json!({ "text": text })),
            None => err(STATUS_NOT_FOUND, "transcript not found"),
        }
    }
}

fn subagent_usage(app: &Arc<App>, id: &str) -> anyhow::Result<Reply> {
    Ok(match app.sessions.get(id) {
        None => err(STATUS_NOT_FOUND, SESSION_NOT_FOUND),
        Some(rec) => {
            let rows = rec
                .session_id_for_resume()
                .zip(rec.provider.as_deref())
                .map(|(parent, provider)| app.sessions.subagent_usages(provider, &parent))
                .unwrap_or_default();
            Reply::Json(STATUS_OK, serde_json::to_value(rows)?)
        }
    })
}

fn session_activity(app: &Arc<App>, id: &str) -> anyhow::Result<Reply> {
    Ok(match app.sessions.get(id) {
        None => err(STATUS_NOT_FOUND, SESSION_NOT_FOUND),
        Some(rec) if !rec.status.is_live() => Reply::Json(
            STATUS_OK,
            serde_json::to_value(aidp_api_types::SessionActivity::default())?,
        ),
        Some(_) => Reply::Json(
            STATUS_OK,
            serde_json::to_value(
                aidp_gateway_sessions::session_activity::activity_from_events(
                    &app.sessions
                        .live_events(id)
                        .unwrap_or_else(|| app.sessions.events(id)),
                    &|| app.sessions.model_map(),
                ),
            )?,
        ),
    })
}

fn session_run(app: &Arc<App>, id: &str) -> Reply {
    match app.sessions.get(id) {
        None => err(STATUS_NOT_FOUND, SESSION_NOT_FOUND),
        Some(rec) => {
            match aidp_gateway_sessions::runs::for_session_with_run_id(
                aidp_gateway_sessions::models::run_lookup::RunLookup {
                    session_id: &rec.id,
                    cwd: &rec.cwd,
                    started_at: &rec.started_at,
                    workflow_run_id: rec.workflow_run_id.as_deref(),
                },
            ) {
                Some(payload) => Reply::Json(STATUS_OK, payload),
                None => err(STATUS_NOT_FOUND, "no vault run linked to this session"),
            }
        }
    }
}

fn provider_session_history(
    app: &Arc<App>,
    provider: &str,
    id: &str,
    q: &HashMap<String, String>,
) -> anyhow::Result<Reply> {
    let Some(cwd) = text_param(q, "cwd").filter(|cwd| Path::new(cwd).is_absolute()) else {
        return Ok(err(STATUS_BAD_REQUEST, "cwd must be an absolute path"));
    };
    if !cwd_in_registered_project(&app.projects.list(), &cwd) {
        return Ok(err(STATUS_NOT_FOUND, PROJECT_NOT_FOUND));
    }
    let found = app
        .sessions
        .providers()
        .into_iter()
        .find(|candidate| candidate.id() == provider);
    Ok(match found.map(|found| found.session_history(&cwd, id)) {
        None => err(STATUS_NOT_FOUND, PROVIDER_NOT_FOUND),
        Some(Ok(events)) => Reply::Json(STATUS_OK, json!({ "events": events })),
        Some(Err(e)) => api_err(anyhow::Error::from(e)),
    })
}

fn cancel_queued(app: &Arc<App>, id: &str) -> Reply {
    match app.sessions.queue_cancel(id) {
        Ok(Some(_)) => ok(),
        Ok(None) => err(STATUS_NOT_FOUND, QUEUE_ENTRY_NOT_FOUND),
        Err(error) => err(STATUS_INTERNAL, format!("{error:#}")),
    }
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
    query: &aidp_gateway_base::models::session_query::SessionQuery,
    want: usize,
) -> Vec<SessionRecord> {
    let mut fetch = want;
    loop {
        let mut found =
            app.sessions
                .query(&aidp_gateway_base::models::session_query::SessionQuery {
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
        .map(
            |status| aidp_gateway_base::models::session_query::SessionQuery {
                status: Some(status),
                origins: Some(origins.clone()),
                ..Default::default()
            },
        )
        .collect();
    let (workflows, chats) = crate::unified_sessions::split_workflows(origins);
    let since = crate::unified_sessions::idle_limit(chrono::Utc::now());
    let recent = [(chats, None), (workflows, Some(since))]
        .into_iter()
        .filter(|(kinds, _)| !kinds.is_empty())
        .map(
            |(kinds, open_ticket_since)| aidp_gateway_base::models::session_query::SessionQuery {
                origins: Some(kinds),
                open_ticket_since,
                by_activity: true,
                ..Default::default()
            },
        );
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
            message: "cannot locate the home directory".to_string(),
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
        .filter(|g| {
            aidp_gateway_sessions::sessions::SELF_APPROVABLE_GATES_FROM_HTTP.contains(&g.trim())
        })
        .collect();
    if filtered.is_empty() {
        None
    } else {
        Some(filtered)
    }
}

/// Replays persisted events, then follows; ends with `{type:"done"}` once the session is over.
pub(super) fn session_stream(app: &Arc<App>, id: &str) -> ChanReader {
    let owner = app.clone();
    let id = id.to_string();
    sse_reader(app, "session", Some(id.clone()), move |sink| {
        if !sink.connected() {
            return;
        }
        let mut cursor = aidp_gateway_base::models::event_cursor::EventCursor::default();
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
        workspace: Some(
            aidp_gateway_base::models::workspace_request::WorkspaceRequest {
                kind: aidp_gateway_base::models::enums::workspace_kind::WorkspaceKind::Path,
                ticket: None,
                name: None,
                path: Some(parent.cwd),
            },
        ),
        resume_from: Some(parent.id),
        origin: Some(origin),
        auto_close: Some(auto_close),
        ..Default::default()
    }
}
