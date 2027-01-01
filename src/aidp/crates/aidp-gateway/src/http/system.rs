//! Daemon status, events, inbox, preferences, MCP servers and Hermes jobs.

use super::*;
use crate::models::constants::dictation::{DICTATION_SEGMENT, NOT_CONFIGURED};
use crate::models::constants::mcp_hub::{
    INVALID_LIST, MCP_HUB_SEGMENT, NO_SKILL_ROOT, UNKNOWN_WORKFLOW, WORKFLOWS_SEGMENT,
};
use crate::models::enums::mcp_server_source::McpServerSource;
use crate::models::mcp_hub_list_input::McpHubListInput;
use crate::models::mcp_workflow_override_input::McpWorkflowOverrideInput;
use aidp_gateway_base::models::enums::mcp_workflow_kind::McpWorkflowKind;
use aidp_util::sync::lock;

const DEFAULT_EVENTS_LIMIT: usize = 100;
const DEFAULT_ACTIVITY_LIMIT: usize = 50;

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
    let qn = |key: &str, default: usize| number_param(q, key, default);
    Ok(match (method.clone(), segs) {
        (
            Method::Post,
            [aidp_gateway_base::models::constants::mcp_configuration::RUNTIME_SEGMENT, aidp_gateway_base::models::constants::mcp_configuration::CONFIGURATIONS_SEGMENT],
        ) => put_mcp_configuration(app, body)?,
        (
            Method::Get,
            [crate::models::constants::mcp_servers::MCP_SEGMENT, crate::models::constants::mcp_servers::SERVERS_SEGMENT],
        ) => list_mcp_servers(app, q)?,
        (
            Method::Put,
            [crate::models::constants::mcp_servers::MCP_SEGMENT, crate::models::constants::mcp_servers::SERVERS_SEGMENT, name],
        ) => put_mcp_server(app, name, q, body)?,
        (
            Method::Delete,
            [crate::models::constants::mcp_servers::MCP_SEGMENT, crate::models::constants::mcp_servers::SERVERS_SEGMENT, name],
        ) => delete_mcp_server(app, name, q)?,
        (Method::Post, [DICTATION_SEGMENT, "session"]) => open_dictation_session(app)?,
        (Method::Get, ["gateway", "status"]) => Reply::Json(STATUS_OK, status_json(app)),

        (Method::Get, ["health"]) => Reply::Json(STATUS_OK, liveness_payload(app)),
        (Method::Get, ["diagnostics"]) => Reply::Json(STATUS_OK, diagnostics_payload(app)),
        (Method::Post, ["health", "cleanup"]) => cleanup_health(app),

        (Method::Post, ["events", "token"]) => mint_events_token(app),
        (Method::Get, ["events"]) => {
            Reply::Stream(Box::new(event_stream(app, qn("since", 0) as u64)))
        }
        (Method::Get, ["events", "recent"]) => Reply::Json(
            STATUS_OK,
            json!(app.bus.recent(qn(QUERY_LIMIT, DEFAULT_EVENTS_LIMIT), 0)),
        ),

        (Method::Get, ["inbox"]) => inbox(app, q),
        (
            Method::Get,
            [crate::models::constants::model_update::INBOX_SEGMENT, crate::models::constants::model_update::MODEL_UPDATE_SEGMENT],
        ) => model_update_inbox(app)?,
        (
            Method::Post,
            [crate::models::constants::model_update::INBOX_SEGMENT, crate::models::constants::model_update::MODEL_UPDATE_SEGMENT, "decide"],
        ) => decide_model_update(app, body)?,

        (Method::Get, [crate::models::constants::agent_tools::AGENT_TOOLS_SEGMENT]) => {
            agent_tools(app, q)?
        }
        (Method::Get, [MCP_HUB_SEGMENT]) => mcp_hub(app),
        (Method::Put, [MCP_HUB_SEGMENT]) => put_mcp_hub(app, body),
        (Method::Get, [MCP_HUB_SEGMENT, WORKFLOWS_SEGMENT]) => mcp_hub_workflows(app),
        (Method::Put, [MCP_HUB_SEGMENT, WORKFLOWS_SEGMENT, kind, id]) => {
            put_mcp_hub_workflow(app, kind, id, body)
        }
        (Method::Get, ["hermes", "cron"]) => Reply::Json(
            STATUS_OK,
            serde_json::to_value(crate::hermes_cron::list_jobs())?,
        ),
        (Method::Put, ["hermes", "cron", id]) => put_hermes_cron(id, body)?,
        (Method::Get, ["ui-prefs"]) => get_ui_prefs(app),
        (Method::Patch, ["ui-prefs"]) => patch_ui_prefs(app, body)?,
        (Method::Get, [providers, id, models])
            if *providers == aidp_gateway_base::models::constants::http_api::PROVIDERS_SEGMENT
                && *models == "models" =>
        {
            provider_models(app, id)
        }
        _ => err(STATUS_NOT_FOUND, ROUTE_NOT_FOUND),
    })
}

fn put_mcp_configuration(app: &Arc<App>, body: Value) -> anyhow::Result<Reply> {
    let request = serde_json::from_value::<
        crate::models::mcp_configuration_request::McpConfigurationRequest,
    >(body);
    Ok(match request {
        Ok(request) => match app
            .sessions
            .mcp_configurations()
            .upsert(request.id.clone(), request.configuration)
        {
            Ok(()) => Reply::Json(
                STATUS_OK,
                serde_json::to_value(
                    crate::models::mcp_configuration_registered::McpConfigurationRegistered {
                        id: request.id,
                    },
                )?,
            ),
            Err(error) => err(STATUS_BAD_REQUEST, error.to_string()),
        },
        Err(_) => err(
            STATUS_BAD_REQUEST,
            aidp_gateway_base::models::constants::mcp_configuration::INVALID_REQUEST,
        ),
    })
}

fn list_mcp_servers(app: &Arc<App>, q: &HashMap<String, String>) -> anyhow::Result<Reply> {
    Ok(mcp_servers_reply(
        app,
        text_param(q, crate::models::constants::mcp_servers::PROJECT_QUERY),
        |root, _, source| {
            let servers =
                crate::mcp_servers::list_servers(root, source, app.sessions.mcp_configurations())?;
            Ok(Reply::Json(STATUS_OK, serde_json::to_value(servers)?))
        },
    ))
}

fn put_mcp_server(
    app: &Arc<App>,
    name: &str,
    q: &HashMap<String, String>,
    body: Value,
) -> anyhow::Result<Reply> {
    let Ok(request) = serde_json::from_value::<
        crate::models::mcp_server_upsert_request::McpServerUpsertRequest,
    >(body) else {
        return Ok(err(
            STATUS_BAD_REQUEST,
            aidp_gateway_base::models::constants::mcp_configuration::INVALID_REQUEST,
        ));
    };
    Ok(mcp_servers_reply(
        app,
        text_param(q, crate::models::constants::mcp_servers::PROJECT_QUERY),
        |root, scope, source| {
            let summary = crate::mcp_servers::upsert_server(root, name, request, source)?;
            sync_mcp_registry(app, scope, root);
            Ok(Reply::Json(STATUS_OK, serde_json::to_value(summary)?))
        },
    ))
}

fn delete_mcp_server(
    app: &Arc<App>,
    name: &str,
    q: &HashMap<String, String>,
) -> anyhow::Result<Reply> {
    Ok(mcp_servers_reply(
        app,
        text_param(q, crate::models::constants::mcp_servers::PROJECT_QUERY),
        |root, scope, _| {
            if !crate::mcp_servers::delete_server(root, name)? {
                return Ok(err(
                    STATUS_NOT_FOUND,
                    crate::models::constants::mcp_servers::UNKNOWN_SERVER,
                ));
            }
            sync_mcp_registry(app, scope, root);
            Ok(ok())
        },
    ))
}

fn open_dictation_session(app: &Arc<App>) -> anyhow::Result<Reply> {
    let Some(home) = aidp_util::paths::home_dir() else {
        return Ok(err(STATUS_NOT_FOUND, NOT_CONFIGURED));
    };
    let projects: Vec<String> = app
        .projects
        .list()
        .into_iter()
        .map(|project| project.name)
        .collect();
    Ok(
        match crate::dictation::open_session(
            &home.join(aidp_util::names::AIDP_DIR),
            &projects,
            &crate::dictation::mint_token,
        ) {
            Ok(session) => Reply::Json(STATUS_OK, serde_json::to_value(session)?),
            Err((status, message)) => err(status.status(), message),
        },
    )
}

fn cleanup_health(app: &Arc<App>) -> Reply {
    let ids = app.sessions.purge_orphaned();
    let sweep = app.dispatcher.sweep_worktrees();
    Reply::Json(STATUS_OK, crate::health::cleanup_json(&ids, &sweep))
}

fn mint_events_token(app: &Arc<App>) -> Reply {
    match mint_sse_token(app) {
        Some(token) => Reply::Json(
            STATUS_OK,
            json!({ "token": token, "expiresIn": SSE_TOKEN_TTL.as_secs() }),
        ),
        None => err(STATUS_UNAVAILABLE, TOO_MANY_REQUESTS_MESSAGE),
    }
}

fn inbox(app: &Arc<App>, q: &HashMap<String, String>) -> Reply {
    let sessions = app.sessions.search(None, None, None, 500);
    let runs = app.automations.list_runs(None, 200);
    let attention = app.pr_attention.list(true);
    let mut entries = crate::inbox::build_inbox(
        &sessions,
        &runs,
        &attention,
        &aidp_gateway_base::time::now_iso(),
    );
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
    entries.truncate(number_param(q, QUERY_LIMIT, DEFAULT_ACTIVITY_LIMIT));
    Reply::Json(STATUS_OK, json!(entries))
}

fn model_update_inbox(app: &Arc<App>) -> anyhow::Result<Reply> {
    Ok(match crate::model_update::load_proposal(&app.state_dir) {
        Ok(Some(proposal)) => Reply::Json(STATUS_OK, serde_json::to_value(proposal)?),
        Ok(None) => err(
            STATUS_NOT_FOUND,
            crate::models::constants::model_update::NOT_FOUND_MESSAGE,
        ),
        Err(error) => err(STATUS_INTERNAL, error),
    })
}

fn decide_model_update(app: &Arc<App>, body: Value) -> anyhow::Result<Reply> {
    use crate::models::constants::model_update::*;
    use crate::models::enums::model_update_error::ModelUpdateError;
    use crate::models::model_update_decide_request::ModelUpdateDecideRequest;
    let Ok(request) = serde_json::from_value::<ModelUpdateDecideRequest>(body) else {
        return Ok(err(
            STATUS_BAD_REQUEST,
            "corps invalide : attendu {decision: apply|ignore, map?}",
        ));
    };
    Ok(
        match crate::model_update::decide(
            &app.state_dir,
            request.decision,
            &request.map,
            Arc::clone(&app.model_update_in_flight),
        ) {
            Ok(proposal) => Reply::Json(STATUS_ACCEPTED, serde_json::to_value(proposal)?),
            Err(ModelUpdateError::NotFound) => err(STATUS_NOT_FOUND, NOT_FOUND_MESSAGE),
            Err(ModelUpdateError::AlreadyRunning) => err(
                STATUS_CONFLICT,
                "une mise à jour de modèle est déjà en cours",
            ),
            Err(ModelUpdateError::AlreadyDecided) => {
                err(STATUS_CONFLICT, "proposition déjà traitée")
            }
            Err(ModelUpdateError::InvalidMap) => err(
                STATUS_BAD_REQUEST,
                "paire de remplacement non autorisée par la proposition",
            ),
            Err(ModelUpdateError::Unavailable(message)) => err(STATUS_UNAVAILABLE, message),
            Err(ModelUpdateError::Io(message)) => err(STATUS_INTERNAL, message),
        },
    )
}

fn agent_tools(app: &Arc<App>, q: &HashMap<String, String>) -> anyhow::Result<Reply> {
    Ok(match text_param(q, "cwd") {
        None => err(
            STATUS_BAD_REQUEST,
            crate::models::constants::slash_commands::CWD_REQUIRED,
        ),
        Some(cwd) => {
            let registered_servers = lock(&app.sessions.mcp_configurations().configurations)
                .values()
                .flat_map(|configuration| configuration.servers.clone())
                .collect();
            let home = aidp_util::paths::home_dir();
            let local = crate::slash_commands::local_app_data();
            let tools = crate::agent_tools::collect(&crate::agent_tools::AgentToolsSources {
                cwd: std::path::Path::new(&cwd),
                boundary: None,
                home: home.as_deref(),
                local_app_data: local.as_deref(),
                registered_servers,
                variable_defined: &|name| std::env::var_os(name).is_some(),
            });
            Reply::Json(STATUS_OK, serde_json::to_value(tools)?)
        }
    })
}

fn mcp_hub(app: &Arc<App>) -> Reply {
    Reply::Json(
        STATUS_OK,
        json!(crate::mcp_hub_catalog::defaults(
            app.sessions.mcp_hub(),
            &crate::mcp_hub_catalog::definitions(None)
        )),
    )
}

fn put_mcp_hub(app: &Arc<App>, body: Value) -> Reply {
    match serde_json::from_value::<McpHubListInput>(body) {
        Err(_) => err(STATUS_BAD_REQUEST, INVALID_LIST),
        Ok(input) => match crate::mcp_hub_catalog::set_defaults(
            app.sessions.mcp_hub(),
            &crate::mcp_hub_catalog::definitions(None),
            input.enabled,
        ) {
            Ok(view) => Reply::Json(STATUS_OK, json!(view)),
            Err(error) => api_err(&error),
        },
    }
}

fn mcp_hub_workflows(app: &Arc<App>) -> Reply {
    match app.sessions.configured_skill_root() {
        None => err(STATUS_NOT_FOUND, NO_SKILL_ROOT),
        Some(root) => match crate::mcp_workflows::list(app.sessions.mcp_hub(), &root) {
            Ok(view) => Reply::Json(STATUS_OK, json!(view)),
            Err(error) => api_err(&error),
        },
    }
}

fn put_mcp_hub_workflow(app: &Arc<App>, kind: &str, id: &str, body: Value) -> Reply {
    match (
        serde_json::from_value::<McpWorkflowKind>(json!(kind)),
        serde_json::from_value::<McpWorkflowOverrideInput>(body),
        app.sessions.configured_skill_root(),
    ) {
        (Err(_), _, _) => err(STATUS_NOT_FOUND, UNKNOWN_WORKFLOW),
        (_, Err(_), _) => err(
            STATUS_BAD_REQUEST,
            "expected {\"enabled\": [server] | null}",
        ),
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

fn put_hermes_cron(id: &str, body: Value) -> anyhow::Result<Reply> {
    use crate::models::enums::hermes_cron_error::HermesCronError;
    Ok(match body.get("enabled").and_then(Value::as_bool) {
        None => err(STATUS_BAD_REQUEST, "body must be {\"enabled\": true|false}"),
        Some(enabled) => match crate::hermes_cron::set_enabled(id, enabled) {
            Ok(job) => Reply::Json(STATUS_OK, serde_json::to_value(job)?),
            Err(HermesCronError::InvalidId) => err(STATUS_BAD_REQUEST, "invalid cron job id"),
            Err(HermesCronError::NotFound) => err(STATUS_NOT_FOUND, "cron job not found"),
            Err(HermesCronError::Unavailable(message)) => err(STATUS_UNAVAILABLE, message),
            Err(HermesCronError::TimedOut) => {
                err(STATUS_GATEWAY_TIMEOUT, "hermes cron command timed out")
            }
            Err(HermesCronError::Failed(message)) => err(STATUS_BAD_GATEWAY, message),
        },
    })
}

fn get_ui_prefs(app: &Arc<App>) -> Reply {
    match aidp_state::db::StateDb::shared(&aidp_state::paths::db_path(&app.state_dir))
        .and_then(|database| aidp_state::ui_prefs::all(&database))
    {
        Ok(prefs) => Reply::Json(STATUS_OK, json!(prefs)),
        Err(error) => err(STATUS_INTERNAL, format!("{error:#}")),
    }
}

fn patch_ui_prefs(app: &Arc<App>, body: Value) -> anyhow::Result<Reply> {
    Ok(match body.as_object() {
        None => err(STATUS_BAD_REQUEST, "ui-prefs body must be a JSON object"),
        Some(changes) => {
            match aidp_state::db::StateDb::shared(&aidp_state::paths::db_path(&app.state_dir))
                .and_then(|database| {
                    aidp_state::ui_prefs::patch(&database, changes)?;
                    aidp_state::ui_prefs::all(&database)
                }) {
                Ok(prefs) => Reply::Json(STATUS_OK, json!(prefs)),
                Err(error) => err(STATUS_INTERNAL, format!("{error:#}")),
            }
        }
    })
}

fn provider_models(app: &Arc<App>, id: &str) -> Reply {
    match app
        .sessions
        .providers()
        .iter()
        .find(|provider| provider.id() == id)
    {
        Some(provider) => Reply::Json(STATUS_OK, json!({ "models": provider.models() })),
        None => err(
            STATUS_NOT_FOUND,
            crate::models::constants::provider_models::PROVIDER_NOT_FOUND,
        ),
    }
}

/// Reloads the MCP configurations of `scope`; the document is already written, so only a warning.
fn sync_mcp_registry(app: &App, scope: &str, root: &std::path::Path) {
    if let Err(error) =
        crate::mcp_servers::sync_registry(app.sessions.mcp_configurations(), scope, root)
    {
        tracing::warn!(%error, "cannot sync MCP registry");
    }
}

/// Mint a single-use SSE token, evicting expired ones first.
pub(super) fn mint_sse_token(app: &App) -> Option<String> {
    let t = aidp_gateway_base::ids::new_token();
    let mut m = lock(&app.sse_tokens);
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
        "aidpBin": app.sessions.runtime_environment().get(aidp_util::env::AIDP_BIN_ENV).cloned().or_else(|| std::env::current_exe().ok().map(|path| path.display().to_string())),
        "vault": app.vault_root.as_ref().map(|vault| vault.display().to_string()),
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
    let sub = app.bus.subscribe();
    let recent = app.bus.recent(100, since);
    sse_reader(app, SSE_STREAM_EVENTS, None, move |sink| {
        if !sink.connected() {
            return;
        }
        let last_replayed = recent.last().and_then(|ev| ev["id"].as_u64()).unwrap_or(0);
        for ev in recent {
            if !sink.send(sse(&ev)) {
                return;
            }
        }
        loop {
            let open = match sub.recv_timeout(SSE_PING_POLL) {
                Ok(ev) if not_replayed(&ev, last_replayed) => sink.send(sse(&ev)),
                Ok(_) => true,
                Err(RecvTimeoutError::Timeout) => sink.keep_alive(),
                Err(RecvTimeoutError::Disconnected) => return,
            };
            if !open {
                return;
            }
        }
    })
}

/// Resolves the `.mcp.json` scope (a project, else the daemon directory) and runs `handle` on it.
pub(super) fn mcp_servers_reply(
    app: &Arc<App>,
    project_id: Option<String>,
    handle: impl FnOnce(&std::path::Path, &str, McpServerSource) -> anyhow::Result<Reply>,
) -> Reply {
    use crate::models::constants::mcp_servers as mcp;
    let (root, scope, source) = match project_id {
        Some(id) => match app.projects.get(&id) {
            Some(project) => (
                PathBuf::from(&project.path),
                project.id,
                McpServerSource::Project,
            ),
            None => return err(STATUS_NOT_FOUND, mcp::UNKNOWN_PROJECT),
        },
        None => match std::env::current_dir() {
            Ok(root) => (
                root,
                mcp::WORKSPACE_REGISTRY_KEY.to_string(),
                McpServerSource::Workspace,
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
