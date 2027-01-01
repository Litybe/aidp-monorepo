//! Daemon status, events, inbox, preferences, MCP servers and Hermes jobs.

use super::*;
use crate::models::constants::dictation::{DICTATION_SEGMENT, NOT_CONFIGURED, SESSION_SEGMENT};
use crate::models::constants::mcp_hub::{
    INVALID_LIST, INVALID_OVERRIDE, MCP_HUB_SEGMENT, NO_SKILL_ROOT, UNKNOWN_WORKFLOW,
    WORKFLOWS_SEGMENT,
};
use crate::models::mcp_hub_list_input::McpHubListInput;
use crate::models::mcp_workflow_override_input::McpWorkflowOverrideInput;
use aidp_gateway_base::models::enums::mcp_workflow_kind::McpWorkflowKind;

pub(super) const QUERY_SINCE: &str = "since";
/// `stream` value of an overflow event raised by `GET /api/events`.
pub(super) const SSE_STREAM_EVENTS: &str = "events";
/// Most live SSE tokens held at once; minting beyond it is refused with `503`.
pub(super) const MAX_SSE_TOKENS: usize = 1024;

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
        (
            Method::Post,
            [crate::models::constants::mcp_configuration::RUNTIME_SEGMENT, crate::models::constants::mcp_configuration::CONFIGURATIONS_SEGMENT],
        ) => {
            let request = serde_json::from_value::<
                crate::models::mcp_configuration_request::McpConfigurationRequest,
            >(body);
            match request {
                Ok(request) => match app.sessions.mcp_configurations().upsert(request.id.clone(), request.configuration) {
                    Ok(()) => Reply::Json(STATUS_OK, serde_json::to_value(crate::models::mcp_configuration_registered::McpConfigurationRegistered { id: request.id })?),
                    Err(_) => err(STATUS_BAD_REQUEST, crate::models::constants::mcp_configuration::INVALID_CONFIGURATION),
                },
                Err(_) => err(STATUS_BAD_REQUEST, crate::models::constants::mcp_configuration::INVALID_REQUEST),
            }
        }
        (
            Method::Get,
            [crate::models::constants::mcp_servers::MCP_SEGMENT, crate::models::constants::mcp_servers::SERVERS_SEGMENT],
        ) => mcp_servers_reply(
            app,
            qs(crate::models::constants::mcp_servers::PROJECT_QUERY),
            |root, _, source| {
                let servers = crate::mcp_servers::list_servers(
                    root,
                    source,
                    app.sessions.mcp_configurations(),
                )?;
                Ok(Reply::Json(STATUS_OK, serde_json::to_value(servers)?))
            },
        ),
        (
            Method::Put,
            [crate::models::constants::mcp_servers::MCP_SEGMENT, crate::models::constants::mcp_servers::SERVERS_SEGMENT, name],
        ) => {
            let Ok(request) = serde_json::from_value::<
                crate::models::mcp_server_upsert_request::McpServerUpsertRequest,
            >(body) else {
                return Ok(err(
                    STATUS_BAD_REQUEST,
                    crate::models::constants::mcp_configuration::INVALID_REQUEST,
                ));
            };
            mcp_servers_reply(
                app,
                qs(crate::models::constants::mcp_servers::PROJECT_QUERY),
                |root, scope, source| {
                    let summary = crate::mcp_servers::upsert_server(root, name, request, source)?;
                    if let Err(error) = crate::mcp_servers::sync_registry(
                        app.sessions.mcp_configurations(),
                        scope,
                        root,
                    ) {
                        tracing::warn!(%error, "cannot sync MCP registry");
                    }
                    Ok(Reply::Json(STATUS_OK, serde_json::to_value(summary)?))
                },
            )
        }
        (
            Method::Delete,
            [crate::models::constants::mcp_servers::MCP_SEGMENT, crate::models::constants::mcp_servers::SERVERS_SEGMENT, name],
        ) => mcp_servers_reply(
            app,
            qs(crate::models::constants::mcp_servers::PROJECT_QUERY),
            |root, scope, _| {
                if !crate::mcp_servers::delete_server(root, name)? {
                    return Ok(err(
                        STATUS_NOT_FOUND,
                        crate::models::constants::mcp_servers::UNKNOWN_SERVER,
                    ));
                }
                if let Err(error) = crate::mcp_servers::sync_registry(
                    app.sessions.mcp_configurations(),
                    scope,
                    root,
                ) {
                    tracing::warn!(%error, "cannot sync MCP registry");
                }
                Ok(ok())
            },
        ),
        (Method::Post, [DICTATION_SEGMENT, SESSION_SEGMENT]) => {
            let Some(home) = aidp_util::paths::home_dir() else {
                return Ok(err(STATUS_NOT_FOUND, NOT_CONFIGURED));
            };
            let projects: Vec<String> = app
                .projects
                .list()
                .into_iter()
                .map(|project| project.name)
                .collect();
            match crate::dictation::open_session(
                &home.join(aidp_util::names::AIDP_DIR),
                &projects,
                &crate::dictation::mint_token,
            ) {
                Ok(session) => Reply::Json(STATUS_OK, serde_json::to_value(session)?),
                Err((status, message)) => err(status.status(), message),
            }
        }
        (Method::Get, ["gateway", "status"]) => Reply::Json(STATUS_OK, status_json(app)),

        (Method::Get, ["health"]) => Reply::Json(STATUS_OK, liveness_payload(app)),
        (Method::Get, ["diagnostics"]) => Reply::Json(STATUS_OK, diagnostics_payload(app)),
        (Method::Post, ["health", "cleanup"]) => {
            let ids = app.sessions.purge_orphaned();
            let sweep = app.dispatcher.sweep_worktrees();
            Reply::Json(STATUS_OK, crate::health::cleanup_json(&ids, &sweep))
        }

        (Method::Post, ["events", "token"]) => match mint_sse_token(app) {
            Some(token) => Reply::Json(
                STATUS_OK,
                json!({ "token": token, "expiresIn": SSE_TOKEN_TTL.as_secs() }),
            ),
            None => err(STATUS_UNAVAILABLE, TOO_MANY_REQUESTS_MESSAGE),
        },
        (Method::Get, ["events"]) => {
            Reply::Stream(Box::new(event_stream(app, qn(QUERY_SINCE, 0) as u64)))
        }
        (Method::Get, ["events", "recent"]) => {
            Reply::Json(STATUS_OK, json!(app.bus.recent(qn(QUERY_LIMIT, 100), 0)))
        }

        (Method::Get, ["inbox"]) => {
            let sessions = app.sessions.search(None, None, None, 500);
            let runs = app.automations.list_runs(None, 200);
            let attention = app.pr_attention.list(true);
            let mut entries =
                crate::inbox::build_inbox(&sessions, &runs, &attention, &crate::time::now_iso());
            match crate::model_update::load_proposal(&app.state_dir) {
                Ok(Some(proposal)) => {
                    if let Some(entry) = crate::model_update::inbox_entry(&proposal) {
                        entries.push(entry);
                    }
                }
                Ok(None) => {}
                Err(error) => {
                    tracing::error!(
                        path = %crate::model_update::proposal_path(&app.state_dir).display(),
                        error = %error,
                        "failed to read model update proposal"
                    );
                }
            }
            if let Some(engine) = app.flows.as_ref() {
                let asked = engine.inbox_entries();
                entries.retain(|entry| {
                    entry.session_id.is_none()
                        || !asked.iter().any(|ask| ask.session_id == entry.session_id)
                });
                entries.extend(asked);
            }
            entries.truncate(qn(QUERY_LIMIT, 50));
            Reply::Json(STATUS_OK, json!(entries))
        }
        (
            Method::Get,
            [crate::models::constants::model_update::INBOX_SEGMENT, crate::models::constants::model_update::MODEL_UPDATE_SEGMENT],
        ) => match crate::model_update::load_proposal(&app.state_dir) {
            Ok(Some(proposal)) => Reply::Json(STATUS_OK, serde_json::to_value(proposal)?),
            Ok(None) => err(
                STATUS_NOT_FOUND,
                crate::models::constants::model_update::NOT_FOUND_MESSAGE,
            ),
            Err(error) => err(STATUS_INTERNAL, error),
        },
        (
            Method::Post,
            [crate::models::constants::model_update::INBOX_SEGMENT, crate::models::constants::model_update::MODEL_UPDATE_SEGMENT, crate::models::constants::model_update::DECIDE_SEGMENT],
        ) => {
            use crate::models::constants::model_update::*;
            use crate::models::enums::model_update_error::ModelUpdateError;
            use crate::models::model_update_decide_request::ModelUpdateDecideRequest;
            let Ok(request) = serde_json::from_value::<ModelUpdateDecideRequest>(body) else {
                return Ok(err(STATUS_BAD_REQUEST, INVALID_BODY_MESSAGE));
            };
            match crate::model_update::decide(
                &app.state_dir,
                request.decision,
                &request.map,
                Arc::clone(&app.model_update_in_flight),
            ) {
                Ok(proposal) => Reply::Json(STATUS_ACCEPTED, serde_json::to_value(proposal)?),
                Err(ModelUpdateError::NotFound) => err(STATUS_NOT_FOUND, NOT_FOUND_MESSAGE),
                Err(ModelUpdateError::AlreadyRunning) => {
                    err(STATUS_CONFLICT, ALREADY_RUNNING_MESSAGE)
                }
                Err(ModelUpdateError::AlreadyDecided) => {
                    err(STATUS_CONFLICT, ALREADY_DECIDED_MESSAGE)
                }
                Err(ModelUpdateError::InvalidMap) => err(STATUS_BAD_REQUEST, INVALID_MAP_MESSAGE),
                Err(ModelUpdateError::Unavailable(message)) => err(STATUS_UNAVAILABLE, message),
                Err(ModelUpdateError::Io(message)) => err(STATUS_INTERNAL, message),
            }
        }

        (Method::Get, [crate::models::constants::agent_tools::AGENT_TOOLS_SEGMENT]) => {
            match qs(crate::models::constants::agent_tools::CWD_QUERY) {
                None => err(
                    STATUS_BAD_REQUEST,
                    crate::models::constants::slash_commands::CWD_REQUIRED,
                ),
                Some(cwd) => {
                    let registered_servers =
                        crate::sync::lock(&app.sessions.mcp_configurations().configurations)
                            .values()
                            .flat_map(|configuration| configuration.servers.clone())
                            .collect();
                    let home = aidp_util::paths::home_dir();
                    let local = crate::slash_commands::local_app_data();
                    let tools =
                        crate::agent_tools::collect(&crate::agent_tools::AgentToolsSources {
                            cwd: std::path::Path::new(&cwd),
                            boundary: None,
                            home: home.as_deref(),
                            local_app_data: local.as_deref(),
                            registered_servers,
                            variable_defined: &|name| std::env::var_os(name).is_some(),
                        });
                    Reply::Json(STATUS_OK, serde_json::to_value(tools)?)
                }
            }
        }
        (Method::Get, [MCP_HUB_SEGMENT]) => Reply::Json(
            STATUS_OK,
            json!(crate::mcp_hub_catalog::defaults(
                app.sessions.mcp_hub(),
                &crate::mcp_hub_catalog::definitions(None)
            )),
        ),
        (Method::Put, [MCP_HUB_SEGMENT]) => match serde_json::from_value::<McpHubListInput>(body) {
            Err(_) => err(STATUS_BAD_REQUEST, INVALID_LIST),
            Ok(input) => match crate::mcp_hub_catalog::set_defaults(
                app.sessions.mcp_hub(),
                &crate::mcp_hub_catalog::definitions(None),
                input.enabled,
            ) {
                Ok(view) => Reply::Json(STATUS_OK, json!(view)),
                Err(error) => api_err(&error),
            },
        },
        (Method::Get, [MCP_HUB_SEGMENT, WORKFLOWS_SEGMENT]) => {
            match app.sessions.configured_skill_root() {
                None => err(STATUS_NOT_FOUND, NO_SKILL_ROOT),
                Some(root) => match crate::mcp_workflows::list(app.sessions.mcp_hub(), &root) {
                    Ok(view) => Reply::Json(STATUS_OK, json!(view)),
                    Err(error) => api_err(&error),
                },
            }
        }
        (Method::Put, [MCP_HUB_SEGMENT, WORKFLOWS_SEGMENT, kind, id]) => {
            match (
                serde_json::from_value::<McpWorkflowKind>(json!(kind)),
                serde_json::from_value::<McpWorkflowOverrideInput>(body),
                app.sessions.configured_skill_root(),
            ) {
                (Err(_), _, _) => err(STATUS_NOT_FOUND, UNKNOWN_WORKFLOW),
                (_, Err(_), _) => err(STATUS_BAD_REQUEST, INVALID_OVERRIDE),
                (_, _, None) => err(STATUS_NOT_FOUND, NO_SKILL_ROOT),
                (Ok(kind), Ok(input), Some(root)) => match crate::mcp_workflows::set_override(
                    app.sessions.mcp_hub(),
                    &root,
                    &crate::mcp_hub_catalog::definitions(None),
                    kind,
                    id,
                    input.enabled,
                ) {
                    Ok(row) => Reply::Json(STATUS_OK, json!(row)),
                    Err(error) => api_err(&error),
                },
            }
        }
        (Method::Get, ["hermes", "cron"]) => Reply::Json(
            STATUS_OK,
            serde_json::to_value(crate::hermes_cron::list_jobs())?,
        ),
        (Method::Put, ["hermes", "cron", id]) => {
            use crate::models::constants::hermes_cron::*;
            use crate::models::enums::hermes_cron_error::HermesCronError;
            match body.get(ENABLED_BODY_KEY).and_then(Value::as_bool) {
                None => err(STATUS_BAD_REQUEST, ENABLED_REQUIRED_MESSAGE),
                Some(enabled) => match crate::hermes_cron::set_enabled(id, enabled) {
                    Ok(job) => Reply::Json(STATUS_OK, serde_json::to_value(job)?),
                    Err(HermesCronError::InvalidId) => err(STATUS_BAD_REQUEST, INVALID_ID_MESSAGE),
                    Err(HermesCronError::NotFound) => err(STATUS_NOT_FOUND, JOB_NOT_FOUND_MESSAGE),
                    Err(HermesCronError::Unavailable(message)) => err(STATUS_UNAVAILABLE, message),
                    Err(HermesCronError::TimedOut) => err(STATUS_GATEWAY_TIMEOUT, TIMEOUT_MESSAGE),
                    Err(HermesCronError::Failed(message)) => err(STATUS_BAD_GATEWAY, message),
                },
            }
        }
        (Method::Get, ["ui-prefs"]) => {
            match aidp_state::StateDb::shared(&aidp_state::db_path(&app.state_dir))
                .and_then(|database| aidp_state::ui_prefs::all(&database))
            {
                Ok(prefs) => Reply::Json(STATUS_OK, json!(prefs)),
                Err(error) => err(STATUS_INTERNAL, format!("{error:#}")),
            }
        }
        (Method::Patch, ["ui-prefs"]) => match body.as_object() {
            None => err(STATUS_BAD_REQUEST, "ui-prefs body must be a JSON object"),
            Some(changes) => {
                match aidp_state::StateDb::shared(&aidp_state::db_path(&app.state_dir)).and_then(
                    |database| {
                        aidp_state::ui_prefs::patch(&database, changes)?;
                        aidp_state::ui_prefs::all(&database)
                    },
                ) {
                    Ok(prefs) => Reply::Json(STATUS_OK, json!(prefs)),
                    Err(error) => err(STATUS_INTERNAL, format!("{error:#}")),
                }
            }
        },
        (Method::Get, [providers, id, models])
            if *providers == crate::models::constants::provider_models::SEGMENT_PROVIDERS
                && *models == crate::models::constants::provider_models::SEGMENT_MODELS =>
        {
            match app
                .sessions
                .providers()
                .iter()
                .find(|provider| provider.id() == *id)
            {
                Some(provider) => Reply::Json(STATUS_OK, json!({ "models": provider.models() })),
                None => err(
                    STATUS_NOT_FOUND,
                    crate::models::constants::provider_models::PROVIDER_NOT_FOUND,
                ),
            }
        }
        _ => err(STATUS_NOT_FOUND, ROUTE_NOT_FOUND),
    })
}

/// Mint a single-use SSE token, evicting expired ones first.
pub(super) fn mint_sse_token(app: &App) -> Option<String> {
    let t = crate::ids::new_id().replace('-', "");
    let mut m = crate::sync::lock(&app.sse_tokens);
    m.retain(|_, at| at.elapsed() <= SSE_TOKEN_TTL);
    if m.len() >= MAX_SSE_TOKENS {
        return None;
    }
    m.insert(t.clone(), Instant::now());
    Some(t)
}

pub(super) fn status_json(app: &App) -> Value {
    let autos = app.automations.list();
    json!({
        "uptimeSec": (now_ms() - app.started_ms) / 1000,
        "startedAt": app.started_at,
        "sessions": { "running": app.sessions.running_count(), "queued": app.sessions.queue_depth(), "total": app.sessions.total() },
        "automations": { "enabled": autos.iter().filter(|a| a.enabled).count(), "total": autos.len() },
        "hooksEnabled": !app.hook_token.is_empty(),
        "skillRoot": app.skill_root.as_ref().map(|p| p.display().to_string()),
        "aidpBin": app.sessions.runtime_environment().get(crate::models::constants::flow_execution::AIDP_BIN_ENV).cloned().or_else(|| std::env::current_exe().ok().map(|path| path.display().to_string())),
        "vault": (!app.vault_root.as_os_str().is_empty()).then(|| app.vault_root.display().to_string()),
        "stateDir": app.state_dir.display().to_string(),
        "rateLimit": app.sessions.rate_limit(),
        crate::models::constants::runtime_api::CAPABILITIES: crate::models::gateway_capabilities::GatewayCapabilities::CURRENT,
    })
}

/// Liveness body of `GET /api/health`, built from memory only.
pub(super) fn liveness_payload(app: &App) -> Value {
    json!({
        "ok": true,
        "uptimeSec": (now_ms() - app.started_ms) / 1000,
        "startedAt": app.started_at,
        "version": env!("CARGO_PKG_VERSION"),
    })
}

/// Full report of `GET /api/diagnostics`: doctor, login, providers, threads.
pub(super) fn diagnostics_payload(app: &App) -> Value {
    let mut v =
        crate::health::health_json(&app.state_dir, &app.sessions, !app.hook_token.is_empty());
    v["auth"] = json!({
        "uiTokenConfigured": !app.ui_token.is_empty(),
        "readOnly": app.read_only,
    });
    let config_error = app.dispatcher.refresh_config_error();
    v["config"] = json!({ "ok": config_error.is_none(), "error": config_error });
    if config_error.is_some() {
        v["ok"] = json!(false);
    }
    let documents = crate::unreadable_documents::unreadable_documents(&app.state_dir);
    if !documents.is_empty() {
        v["ok"] = json!(false);
    }
    v["documents"] = json!(documents);
    v["threads"]["requestsInFlight"] = json!(app.inflight_requests.load(Ordering::SeqCst));
    v["threads"]["requestsCeiling"] = json!(app.max_inflight_requests);
    v
}

/// Whether the bus event `ev` is past the last replayed id, so it has not been sent yet.
pub(super) fn not_replayed(ev: &Value, last_replayed: u64) -> bool {
    ev["id"].as_u64().is_none_or(|id| id > last_replayed)
}

/// Replays the recent bus events, then follows the bus, sending a connect frame first
/// so `EventSource` fires `open`.
pub(super) fn event_stream(app: &Arc<App>, since: u64) -> ChanReader {
    let (tx, rx) = sync_channel::<Vec<u8>>(SSE_CHANNEL_CAPACITY);
    let sub = app.bus.subscribe();
    let recent = app.bus.recent(100, since);
    let app = app.clone();
    thread::spawn(move || {
        let forward = |frame: Vec<u8>| forward_frame(&app, &tx, frame, SSE_STREAM_EVENTS, None);
        if !forward(b": connected\n\n".to_vec()) {
            return;
        }
        let last_replayed = recent.last().and_then(|ev| ev["id"].as_u64()).unwrap_or(0);
        for ev in recent {
            if !forward(sse(&ev)) {
                return;
            }
        }
        let mut last_write = Instant::now();
        loop {
            let frame = match sub.recv_timeout(SSE_PING_POLL) {
                Ok(ev) if not_replayed(&ev, last_replayed) => sse(&ev),
                Ok(_) => continue,
                Err(RecvTimeoutError::Timeout) => {
                    if !ping_due(&app, last_write.elapsed()) {
                        continue;
                    }
                    sse_ping()
                }
                Err(RecvTimeoutError::Disconnected) => return,
            };
            last_write = Instant::now();
            if !forward(frame) {
                return;
            }
        }
    });
    ChanReader {
        rx,
        buf: Vec::new(),
        pos: 0,
    }
}

/// Resolves the `.mcp.json` scope (a project, else the daemon directory) and runs `handle` on it.
pub(super) fn mcp_servers_reply(
    app: &Arc<App>,
    project_id: Option<String>,
    handle: impl FnOnce(&std::path::Path, &str, &str) -> anyhow::Result<Reply>,
) -> Reply {
    use crate::models::constants::mcp_servers as mcp;
    let (root, scope, source) = match project_id {
        Some(id) => match app.projects.get(&id) {
            Some(project) => (
                PathBuf::from(&project.path),
                project.id,
                mcp::SOURCE_PROJECT,
            ),
            None => return err(STATUS_NOT_FOUND, mcp::UNKNOWN_PROJECT),
        },
        None => match std::env::current_dir() {
            Ok(root) => (
                root,
                mcp::WORKSPACE_REGISTRY_KEY.to_string(),
                mcp::SOURCE_WORKSPACE,
            ),
            Err(error) => return api_err(anyhow::Error::from(error)),
        },
    };
    match handle(&root, &scope, source) {
        Ok(reply) => reply,
        Err(error) => {
            match error.downcast_ref::<crate::models::mcp_server_invalid::McpServerInvalid>() {
                Some(invalid) => err(STATUS_BAD_REQUEST, invalid.0),
                None => api_err(error),
            }
        }
    }
}
