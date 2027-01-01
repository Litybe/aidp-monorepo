//! Tickets: listing, edition, manual start and transitions.

use super::*;
use crate::lenient_body::lenient_body;
use crate::models::dispatch_report::DispatchReport;
use crate::models::new_ticket_request::NewTicketRequest;
use crate::models::start_ticket_request::StartTicketRequest;
use crate::models::ticket_cancel_request::TicketCancelRequest;
use crate::models::ticket_complexity_request::TicketComplexityRequest;
use crate::models::ticket_route_request::TicketRouteRequest;
use crate::models::ticket_status_request::TicketStatusRequest;
use crate::models::ticket_terminal_response::TicketTerminalResponse;
use aidp_gateway_base::models::constants::http_api::QUERY_SERVICE;
use aidp_gateway_base::models::constants::ticket_force::EVENT_TICKET_STATUS;
use aidp_gateway_base::models::ticket_flow_request::TicketFlowRequest;
use aidp_tickets::models::constants::cli::DEFAULT_CANCEL_REASON;
use aidp_tickets::models::constants::messages::DETAIL_PURGED_REFUSAL;
use aidp_tickets::models::enums::adoption_reason::AdoptionReason;
use aidp_tickets::models::local_ticket::LocalTicket;
use aidp_tickets::models::track::Track;
use aidp_tickets::transition::transition;
use serde::Deserialize;

const DEFAULT_TICKETS_LIMIT: usize = 200;

pub(super) const QUERY_SOURCE: &str = "source";
pub(super) const SERVICE_REQUIRED_MESSAGE: &str = "service is required";
pub(super) const MANUAL_START_REASON: &str = "manual-start";

/// An unknown ticket stays a 409 here: the studio reads 404 as a missing route.
fn ticket_refusal(error: &anyhow::Error) -> Reply {
    let mut refused = ApiError::typed_or(error, ApiStatus::Conflict);
    if refused.status == ApiStatus::NotFound {
        refused.status = ApiStatus::Conflict;
    }
    api_err(refused)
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
    Ok(match (method.clone(), segs) {
        (Method::Get, ["tickets", aidp_gateway_base::routes::TICKET_COSTS_SEGMENT]) => {
            ticket_costs(app, q)?
        }
        (Method::Get, ["tickets", key, aidp_gateway_base::routes::TICKET_COST_SEGMENT]) => {
            ticket_cost(app, key)
        }
        (
            Method::Get,
            ["tickets", key, aidp_gateway_base::routes::TICKET_COST_SEGMENT, aidp_gateway_sessions::issue_cost::DETAIL_SEGMENT],
        ) => ticket_cost_detail(app, key),
        (Method::Get, ["tickets"]) => list_tickets(app, q)?,
        (Method::Post, ["tickets", "sync"]) => sync_tickets(app, q)?,
        (Method::Post, ["tickets"]) => create_ticket(app, body)?,
        (Method::Get, ["tickets", key, "pr"]) => ticket_pr(app, key, q)?,
        (Method::Get, ["tickets", key, "worktree"]) => get_ticket_worktree(app, key)?,
        (Method::Post, ["tickets", key, "terminal"]) => open_ticket_terminal(app, key)?,
        (Method::Post, ["tickets", key, aidp_gateway_base::routes::TICKET_FLOW_SEGMENT]) => {
            post_ticket_flow(app, key, body)?
        }
        (Method::Get, ["tickets", key, aidp_gateway_base::routes::TICKET_FLOW_SEGMENT]) => {
            get_ticket_flow(app, key)?
        }
        (Method::Get, ["tickets", key]) => get_ticket(app, key)?,
        (Method::Put, ["tickets", key, aidp_gateway_base::routes::TICKET_LINKS_SEGMENT]) => {
            put_ticket_links(app, key, body)?
        }
        (Method::Post, ["tickets", key, "start"]) => start_ticket(app, key, body)?,
        (Method::Post, ["tickets", key, "adopt"]) => adopt_ticket(app, key, body)?,
        (Method::Post, ["tickets", key, "cancel"]) => cancel_ticket(app, key, body)?,
        (Method::Post, ["tickets", key, "route"]) => route_ticket(app, key, body)?,
        (Method::Post, ["tickets", key, "complexity"]) => set_ticket_complexity(app, key, body)?,
        (Method::Post, ["tickets", key, "status"]) => set_ticket_status(app, key, body)?,

        (Method::Post, ["tickets", key, "force"]) => force_ticket(app, key, body)?,

        _ => err(STATUS_NOT_FOUND, ROUTE_NOT_FOUND),
    })
}

fn ticket_costs(app: &Arc<App>, q: &HashMap<String, String>) -> anyhow::Result<Reply> {
    let keys: Option<Vec<String>> = text_param(q, "keys").map(|raw| {
        aidp_util::text::comma_list(&raw)
            .map(str::to_string)
            .collect()
    });
    if keys.as_ref().is_some_and(Vec::is_empty) {
        return Ok(Reply::Json(STATUS_OK, json!({})));
    }
    let all = app
        .sessions
        .stream(aidp_gateway_base::models::session_query::SessionQuery {
            tickets: keys.clone(),
            with_ticket: true,
            ..Default::default()
        });
    let report = aidp_gateway_sessions::cost_routes::ticket_costs_report(
        &all,
        app.vault_root.as_deref(),
        keys.as_deref(),
    );
    Ok(Reply::Json(STATUS_OK, json!(report)))
}

fn ticket_cost(app: &Arc<App>, key: &str) -> Reply {
    let all = app.sessions.ticket_window_records(key);
    let rate_limit = app.sessions.rate_limit();
    match aidp_gateway_sessions::cost_routes::ticket_cost_report(
        key,
        &all,
        app.vault_root.as_deref(),
        rate_limit.as_ref(),
    ) {
        Some(report) => Reply::Json(STATUS_OK, json!(report)),
        None => err(STATUS_NOT_FOUND, "no session or note for this ticket"),
    }
}

fn ticket_cost_detail(app: &Arc<App>, key: &str) -> Reply {
    let all = app
        .sessions
        .query(&aidp_gateway_base::models::session_query::SessionQuery {
            ticket: Some(key.to_string()),
            ..Default::default()
        });
    Reply::Json(
        STATUS_OK,
        json!(aidp_gateway_sessions::issue_cost::issue_cost_report(
            app.vault_root.as_deref(),
            key,
            &all
        )),
    )
}

fn list_tickets(app: &Arc<App>, q: &HashMap<String, String>) -> anyhow::Result<Reply> {
    let store = ticket_store_or_503!(app);
    let status = match text_param(q, QUERY_STATUS) {
        Some(s) => s
            .split(',')
            .map(str::parse::<Status>)
            .collect::<anyhow::Result<Vec<_>>>()?,
        None => Vec::new(),
    };
    let source = match text_param(q, QUERY_SOURCE) {
        Some(s) => Some(s.parse::<Source>()?),
        None => None,
    };
    let filter = ListFilter {
        status,
        service: text_param(q, QUERY_SERVICE),
        source,
        archived: false,
        updated_since_ms: None,
    };
    let names_finished = filter.status.iter().any(|status| status.is_finished());
    let include_done = flag_param(q, "include_done", false);
    let mut tickets = if include_done || names_finished {
        store.list(&filter)?
    } else {
        store.list_live(&filter)?
    };
    order_to_test_lane(&mut tickets);
    tickets.truncate(number_param(q, QUERY_LIMIT, DEFAULT_TICKETS_LIMIT));
    let mut views: Vec<_> = tickets
        .iter()
        .map(crate::ticket_sync::ticket_view)
        .collect();
    crate::ticket_links::attach_list(&store, &tickets, &mut views);
    crate::ticket_flow_summary::attach_list(app.flows.as_ref(), &mut views);
    Ok(Reply::Json(STATUS_OK, json!(views)))
}

fn sync_tickets(app: &Arc<App>, q: &HashMap<String, String>) -> anyhow::Result<Reply> {
    let store = ticket_store_or_503!(app);
    let request = crate::ticket_sync::SyncRequest {
        source: text_param(q, QUERY_SOURCE),
        repo: text_param(q, "repo"),
        limit: text_param(q, "limit").and_then(|v| v.parse().ok()),
        dry_run: flag_param(q, "dry_run", false),
    };
    Ok(match crate::ticket_sync::handle(&store, &request) {
        Ok(report) => Reply::Json(STATUS_OK, report),
        Err(e)
            if e.downcast_ref::<crate::ticket_sync::SyncRefused>()
                .is_some() =>
        {
            err(STATUS_BAD_REQUEST, e)
        }
        Err(e) => api_err(e),
    })
}

fn create_ticket(app: &Arc<App>, body: Value) -> anyhow::Result<Reply> {
    let store = ticket_store_or_503!(app);
    Ok(match create_local_ticket(&store, &body) {
        Ok(v) => Reply::Json(STATUS_OK, v),
        Err(e) => api_err(e),
    })
}

fn ticket_pr(app: &Arc<App>, key: &str, q: &HashMap<String, String>) -> anyhow::Result<Reply> {
    let store = ticket_store_or_503!(app);
    let ticket = match store.get(key) {
        Ok((ticket, _body, _extra)) => ticket,
        Err(e) => return Ok(api_err(e)),
    };
    let Some(project) = app.projects.get(&ticket.service) else {
        return Ok(err(
            STATUS_NOT_FOUND,
            format!("no project for service {}", ticket.service),
        ));
    };
    let project_dir = PathBuf::from(project.path);
    let refresh = flag_param(q, QUERY_REFRESH, false);
    Ok(pr_reply(aidp_gateway_flows::prs::handle_ticket_pr_cached(
        &app.pr_status,
        &ticket,
        key,
        &project_dir,
        refresh,
    )))
}

fn get_ticket_worktree(app: &Arc<App>, key: &str) -> anyhow::Result<Reply> {
    let store = ticket_store_or_503!(app);
    Ok(match store.get(key) {
        Ok((ticket, _body, _extra)) => {
            Reply::Json(STATUS_OK, json!(ticket_worktree(app, &store, &ticket)))
        }
        Err(e) => api_err(e),
    })
}

fn open_ticket_terminal(app: &Arc<App>, key: &str) -> anyhow::Result<Reply> {
    let store = ticket_store_or_503!(app);
    Ok(match store.get(key) {
        Ok((ticket, _body, _extra)) => {
            let ensured = ticket_terminal(app, &store, &ticket);
            app.route_caches.worktrees.clear();
            match ensured {
                Ok(response) => Reply::Json(STATUS_OK, serde_json::to_value(&response)?),
                Err(error) => api_err(error),
            }
        }
        Err(e) => api_err(e),
    })
}

fn post_ticket_flow(app: &Arc<App>, key: &str, body: Value) -> anyhow::Result<Reply> {
    let Some(engine) = app.flows.as_ref() else {
        return Ok(err(STATUS_UNAVAILABLE, FLOWS_UNAVAILABLE_MESSAGE));
    };
    let store = ticket_store_or_503!(app);
    let ticket = match store.get(key) {
        Ok((ticket, _body, _extra)) => serde_json::to_value(&ticket)?,
        Err(e) => return Ok(api_err(e)),
    };
    if store.detail_purged(key)? {
        return Ok(err(STATUS_CONFLICT, DETAIL_PURGED_REFUSAL));
    }
    let request: TicketFlowRequest = match parse_body_or_default(body) {
        Ok(request) => request,
        Err(error) => return Ok(api_err(error)),
    };
    let reply = aidp_gateway_flows::flows::start_ticket_flow(engine, ticket, request);
    Ok(Reply::Json(reply.status, reply.body))
}

fn get_ticket_flow(app: &Arc<App>, key: &str) -> anyhow::Result<Reply> {
    let Some(engine) = app.flows.as_ref() else {
        return Ok(err(STATUS_UNAVAILABLE, FLOWS_UNAVAILABLE_MESSAGE));
    };
    let reply = aidp_gateway_flows::flows::read_ticket_flow(engine, key);
    Ok(Reply::Json(reply.status, reply.body))
}

fn get_ticket(app: &Arc<App>, key: &str) -> anyhow::Result<Reply> {
    let store = ticket_store_or_503!(app);
    Ok(match store.get(key) {
        Ok((stored, ticket_body, _extra)) => {
            let mut ticket = crate::ticket_sync::ticket_view(&stored);
            crate::ticket_links::attach_one(&store, &mut ticket);
            ticket.detail_purged = store.detail_purged(key)?;
            crate::ticket_flow_summary::attach_one(app.flows.as_ref(), &mut ticket);
            Reply::Json(STATUS_OK, json!({ "ticket": ticket, "body": ticket_body }))
        }
        Err(e) => api_err(e),
    })
}

fn put_ticket_links(app: &Arc<App>, key: &str, body: Value) -> anyhow::Result<Reply> {
    let store = ticket_store_or_503!(app);
    let request = match parse_body(body) {
        Ok(request) => request,
        Err(error) => return Ok(api_err(error)),
    };
    Ok(match crate::ticket_links::put(&store, key, request) {
        Ok(view) => Reply::Json(STATUS_OK, view),
        Err(e) => match e.downcast_ref::<aidp_tickets::models::enums::links_error::LinksError>() {
            Some(aidp_tickets::models::enums::links_error::LinksError::Cycle) => {
                err(STATUS_CONFLICT, e)
            }
            Some(_) => err(STATUS_BAD_REQUEST, e),
            None => api_err(&e),
        },
    })
}

fn start_ticket(app: &Arc<App>, key: &str, body: Value) -> anyhow::Result<Reply> {
    let store = ticket_store_or_503!(app);
    if store.detail_purged(key)? {
        return Ok(err(STATUS_CONFLICT, DETAIL_PURGED_REFUSAL));
    }
    let force = lenient_body::<StartTicketRequest>(&body).force;
    let overrides = match StartOverrides::from_body(&body)
        .and_then(|parsed| parsed.check_service(&store).map(|()| parsed))
        .and_then(|parsed| match &parsed.flow {
            Some(flow) => crate::manual_run::check_flow(app.sessions.configured_skill_root(), flow)
                .map(|()| parsed),
            None => Ok(parsed),
        }) {
        Ok(parsed) => parsed,
        Err(e) => return Ok(api_err(&e)),
    };
    Ok(
        match manual_start_ticket(app, &store, key, force, &overrides) {
            Ok(StartOutcome::Ok(mut v)) => {
                crate::manual_run::attach_launch(&store, key, &mut v);
                Reply::Json(STATUS_OK, v)
            }
            Ok(StartOutcome::Refused { status, message }) => err(status, message),
            Err(e) => ticket_refusal(&e),
        },
    )
}

fn adopt_ticket(app: &Arc<App>, key: &str, body: Value) -> anyhow::Result<Reply> {
    let store = ticket_store_or_503!(app);
    let Some(reference) = serde_json::from_value::<AdoptRequest>(body)
        .ok()
        .and_then(|request| request.pr.gh_reference())
    else {
        return Ok(err(STATUS_BAD_REQUEST, "pr (url or number) is required"));
    };
    Ok(match app.dispatcher.adopt_ticket(&store, key, &reference) {
        Ok(response) => Reply::Json(STATUS_OK, serde_json::to_value(response)?),
        Err(e) => api_err(&e),
    })
}

fn cancel_ticket(app: &Arc<App>, key: &str, body: Value) -> anyhow::Result<Reply> {
    let store = ticket_store_or_503!(app);
    let reason = lenient_body::<TicketCancelRequest>(&body)
        .reason
        .unwrap_or_else(|| DEFAULT_CANCEL_REASON.to_string());
    Ok(
        match cancel_ticket_http(&store, &app.bus, app.flows.as_ref(), key, reason) {
            Ok(v) => Reply::Json(STATUS_OK, v),
            Err(e) => ticket_refusal(&e),
        },
    )
}

fn route_ticket(app: &Arc<App>, key: &str, body: Value) -> anyhow::Result<Reply> {
    let store = ticket_store_or_503!(app);
    let asked: TicketRouteRequest = lenient_body(&body);
    let Some(service) = asked.service.as_deref() else {
        return Ok(err(STATUS_BAD_REQUEST, SERVICE_REQUIRED_MESSAGE));
    };
    Ok(
        match route_ticket_http(&store, key, service, asked.template.as_deref()) {
            Ok(v) => Reply::Json(STATUS_OK, v),
            Err(e) => api_err(e),
        },
    )
}

fn set_ticket_complexity(app: &Arc<App>, key: &str, body: Value) -> anyhow::Result<Reply> {
    let store = ticket_store_or_503!(app);
    let asked: TicketComplexityRequest = lenient_body(&body);
    let size = asked.complexity.as_deref();
    if size.is_some_and(|size| {
        !aidp_tickets::models::constants::complexity::COMPLEXITY_SIZES.contains(&size)
    }) {
        return Ok(err(
            STATUS_BAD_REQUEST,
            "complexity must be small, medium or large",
        ));
    }
    Ok(
        match store.update_with(key, |ticket, _, _| {
            aidp_tickets::complexity::set(ticket, size)
        }) {
            Ok((ticket, ())) => Reply::Json(STATUS_OK, json!(ticket)),
            Err(e) => api_err(e),
        },
    )
}

fn set_ticket_status(app: &Arc<App>, key: &str, body: Value) -> anyhow::Result<Reply> {
    let store = ticket_store_or_503!(app);
    let asked: TicketStatusRequest = lenient_body(&body);
    let Some(status_str) = asked.status.as_deref() else {
        return Ok(err(STATUS_BAD_REQUEST, "status is required"));
    };
    let to = match status_str.parse::<Status>() {
        Ok(s) => s,
        Err(e) => return Ok(api_err(e)),
    };
    let (reason, force) = (asked.reason, asked.force);
    let phase = match asked.phase.as_deref() {
        Some(text) => match model::Phase::parse(text) {
            Some(phase) => Some(phase),
            None => {
                return Ok(err(
                    STATUS_BAD_REQUEST,
                    "phase must be dev, to-test or testing",
                ))
            }
        },
        None => None,
    };
    let same_status = phase.is_some()
        && store
            .get(key)
            .is_ok_and(|(current, _, _)| current.status == to);
    let moved = if same_status {
        Ok(json!({ "key": key, "from": to.as_str(), "to": to.as_str() }))
    } else {
        transition_ticket_http(&store, &app.bus, key, to, reason, force)
    };
    Ok(
        match moved.and_then(|mut v| {
            if let Some(phase) = phase {
                apply_phase_http(&store, key, phase)?;
                v["phase"] = json!(phase.as_str());
            }
            Ok(v)
        }) {
            Ok(v) => Reply::Json(STATUS_OK, v),
            Err(e) => ticket_refusal(&e),
        },
    )
}

fn force_ticket(app: &Arc<App>, key: &str, body: Value) -> anyhow::Result<Reply> {
    let store = ticket_store_or_503!(app);
    let request: crate::models::TicketForceRequest = match parse_body(body) {
        Ok(request) => request,
        Err(error) => return Ok(api_err(error)),
    };
    Ok(
        match crate::ticket_force::force_ticket(&store, &app.bus, app.flows.as_ref(), key, &request)
        {
            Ok(reply) => Reply::Json(STATUS_OK, serde_json::to_value(reply)?),
            Err(e) => api_err(e),
        },
    )
}

/// The body of `GET /api/tickets/:key/worktree`.
#[derive(Serialize)]
pub(super) struct TicketWorktree {
    path: String,
    branch: String,
    exists: bool,
    modified: usize,
}

/// `GET /api/tickets/:key/worktree`: where the ticket's worktree is, whether it exists and
/// how many paths it has modified.
pub(super) fn ticket_worktree(app: &App, store: &TicketStore, ticket: &Ticket) -> TicketWorktree {
    let repo = app
        .projects
        .get(&ticket.service)
        .map(|project| aidp_core::vault::repo_segment(Path::new(&project.path)))
        .unwrap_or_else(|| ticket.service.clone());
    let path =
        aidp_gateway_sessions::worktrees::worktree_path(store.vault_root(), &repo, &ticket.key);
    let (exists, modified) =
        aidp_gateway_sessions::worktrees::state_of(&*aidp_core::host_runner::current(), &path);
    TicketWorktree {
        path: path.display().to_string(),
        branch: aidp_gateway_sessions::worktrees::branch_for(&ticket.key),
        exists,
        modified,
    }
}

/// `POST /api/tickets/:key/terminal`: ensures the ticket worktree; the desk opens the terminal.
pub(super) fn ticket_terminal(
    app: &App,
    store: &TicketStore,
    ticket: &Ticket,
) -> Result<TicketTerminalResponse, ApiError> {
    let started = Instant::now();
    let (project, repo) = ticket_project(app, store, &ticket.key)?;
    info!(key = %ticket.key, elapsed_ms = started.elapsed().as_millis() as u64, "terminal: project resolved");
    let step = Instant::now();
    let reused = aidp_gateway_sessions::worktrees::reuse_existing(
        &*aidp_core::host_runner::current(),
        store.vault_root(),
        &repo,
        &ticket.key,
    );
    info!(key = %ticket.key, found = reused.is_some(), elapsed_ms = step.elapsed().as_millis() as u64, "terminal: reuse check");
    if let Some(ensured) = reused {
        aidp_gateway_sessions::worktrees::complete_preparation(
            &*aidp_core::host_runner::current(),
            Path::new(&project.path),
            &ensured.workspace.path,
            &worktree_copy(app)?,
        )
        .map_err(ApiError::from)?;
        return Ok(TicketTerminalResponse {
            path: ensured.workspace.path.display().to_string(),
            branch: aidp_gateway_sessions::worktrees::branch_for(&ticket.key),
            created: false,
            opened: false,
        });
    }
    let step = Instant::now();
    let ensured = ensure_worktree(app, store, &ticket.key)?;
    info!(key = %ticket.key, elapsed_ms = step.elapsed().as_millis() as u64, "terminal: ensure worktree (fetch + add)");
    let Some(path) = ensured.path else {
        return Err(ApiError {
            status: ApiStatus::Conflict,
            message: ensured.reason.unwrap_or_default(),
        });
    };
    Ok(TicketTerminalResponse {
        path,
        branch: aidp_gateway_sessions::worktrees::branch_for(&ticket.key),
        created: !ensured.reused,
        opened: false,
    })
}

/// Creates a local ticket from a request body, over the public store and note API,
/// as `aidp ticket new` does from its flags.
pub(super) fn create_local_ticket(store: &TicketStore, body: &Value) -> anyhow::Result<Value> {
    let asked: NewTicketRequest = lenient_body(body);
    let service = asked
        .service
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| anyhow!(SERVICE_REQUIRED_MESSAGE))?;
    let summary = asked
        .summary
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| anyhow!("summary is required"))?;
    TicketStore::check_service(store.vault_root(), service, asked.allow_unknown_service)?;

    let issue_type = match asked.issue_type.as_deref() {
        Some(s) => s.parse::<IssueType>()?,
        None => IssueType::Task,
    };
    let priority = match asked.priority.as_deref() {
        Some(s) => s.parse::<Priority>()?,
        None => Priority::Medium,
    };

    let track = asked
        .track
        .as_deref()
        .map(str::parse::<Track>)
        .transpose()?;

    let labels: Vec<String> = asked
        .labels
        .iter()
        .filter_map(|v| v.as_str().map(str::to_string))
        .collect();

    let draft = LocalTicket {
        service: service.to_string(),
        summary: summary.to_string(),
        issue_type,
        priority,
        labels,
        template: asked.template,
        track,
        epic: asked.epic,
        body: asked.body,
    };
    let key = store.create_local(draft, Actor::Human)?;

    Ok(json!({ "key": key }))
}

/// Moves a ticket to a service and, when a template is given, saves it once more,
/// as `aidp-tickets::cli` does.
pub(super) fn route_ticket_http(
    store: &TicketStore,
    key: &str,
    service: &str,
    template: Option<&str>,
) -> anyhow::Result<Value> {
    TicketStore::check_service(store.vault_root(), service, false)?;
    store.move_to_service(key, service)?;
    if let Some(t) = template {
        store.update(key, |ticket, _, _| {
            ticket.template = Some(t.to_string());
            Ok(())
        })?;
    }
    Ok(json!({ "key": key }))
}

/// One human status transition, published on the bus.
pub(super) fn transition_ticket_http(
    store: &TicketStore,
    bus: &Bus,
    key: &str,
    to: Status,
    reason: Option<String>,
    force: bool,
) -> anyhow::Result<Value> {
    let from = transition(store, key, to, reason.clone(), Actor::Human, force)?;
    let event = crate::models::ticket_transition_event::TicketTransitionEvent {
        key,
        status: to.as_str(),
        from: from.as_str(),
        to: to.as_str(),
        reason: reason.as_deref(),
        actor: Actor::Human.as_str(),
    };
    bus.emit(EVENT_TICKET_STATUS, serde_json::to_value(event)?);
    Ok(json!({
        "key": key,
        "from": from.as_str(),
        "to": to.as_str(),
    }))
}

/// Aborts the ticket's active flow, then cancels the ticket; nothing is aborted when the
/// transition is refused.
pub(super) fn cancel_ticket_http(
    store: &TicketStore,
    bus: &Bus,
    flows: Option<&Arc<aidp_gateway_flows::flows::FlowEngine>>,
    key: &str,
    reason: String,
) -> anyhow::Result<Value> {
    let (ticket, _, _) = store.get(key)?;
    model::guard(ticket.status, Status::Cancelled, Actor::Human, true)?;
    crate::ticket_force::abort_active_flow(flows, key, Actor::Human.as_str())?;
    transition_ticket_http(store, bus, key, Status::Cancelled, Some(reason), true)
}

/// Puts the ticket in `phase` and, for a GitHub mirror, writes the matching state label
/// (`to-test`, `testing`); a label failure is left to the next label write-back.
pub(super) fn apply_phase_http(
    store: &TicketStore,
    key: &str,
    phase: model::Phase,
) -> anyhow::Result<()> {
    let (ticket, _) = store.update_with(key, |ticket, _, _| {
        ticket.autopilot.set_phase(phase, SystemClock.now_utc());
        Ok(())
    })?;
    if ticket.github.is_some() && phase != model::Phase::Dev {
        let port = aidp_integrations::github_issues::GhIssuePort::new();
        if let Err(error) =
            aidp_tickets::github_sync::label_ticket(store, &port, key, phase.as_str())
        {
            tracing::warn!(key, %error, "phase label left for the next write-back");
        }
    }
    Ok(())
}

/// Puts the `to-test` tickets of `tickets` in the order the test lane takes them (manual
/// promotion, then bugs, then the oldest entry), each in a slot a `to-test` ticket already held.
pub(super) fn order_to_test_lane(tickets: &mut [model::Ticket]) {
    let slots: Vec<usize> = (0..tickets.len())
        .filter(|&i| tickets[i].autopilot.phase() == model::Phase::ToTest)
        .collect();
    let mut lane: Vec<model::Ticket> = slots.iter().map(|&i| tickets[i].clone()).collect();
    lane.sort_by_key(aidp_tickets::plan::test_lane_key);
    for (slot, ticket) in slots.into_iter().zip(lane) {
        tickets[slot] = ticket;
    }
}

/// What a manual start found out: launched or still queued (`Ok`), or refused for a
/// reason nameable synchronously (`Refused`).
pub(super) enum StartOutcome {
    Ok(Value),
    Refused { status: u16, message: String },
}

/// Whether a manual start has a `-> queued` transition to make; a ticket already in
/// `queued` is only re-armed, as the self-edge is illegal even with `force`.
pub(super) fn manual_start_needs_transition(from: Status) -> bool {
    from != Status::Queued
}

/// A `to-test` ticket still in progress is promoted in its lane, never re-queued.
pub(super) fn is_to_test_in_progress(ticket: &model::Ticket) -> bool {
    ticket.status == Status::InProgress && ticket.autopilot.phase() == model::Phase::ToTest
}

/// Routing fields a manual start may override; an absent field keeps the ticket's own
/// value. Overrides are persisted on the note once the start passes validation.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct StartOverrides {
    pub service: Option<String>,
    pub template: Option<String>,
    pub track: Option<Track>,
    pub flow: Option<String>,
}

impl StartOverrides {
    /// Reads the optional `service`, `template` and `track` of a start request body; blank
    /// values count as absent and an unparsable `track` is an error.
    pub fn from_body(body: &Value) -> anyhow::Result<Self> {
        let asked: StartTicketRequest = lenient_body(body);
        let field = |value: Option<String>| {
            value
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty())
        };
        Ok(Self {
            service: field(asked.service),
            template: field(asked.template),
            track: field(asked.track)
                .map(|value| value.parse::<Track>())
                .transpose()?,
            flow: field(asked.flow),
        })
    }

    /// Applies the template and track overrides onto `ticket`.
    pub fn apply(&self, ticket: &mut Ticket) {
        if let Some(template) = &self.template {
            ticket.template = Some(template.clone());
            // A template alone means "pipeline only": the routed flow must not win over it.
            ticket.flow = None;
        }
        if let Some(flow) = &self.flow {
            ticket.flow = Some(flow.clone());
        }
        if let Some(track) = self.track {
            ticket.track = Some(track);
        }
    }

    /// Refuses a `service` override that is reserved or unknown to the vault.
    pub fn check_service(&self, store: &TicketStore) -> anyhow::Result<()> {
        match &self.service {
            Some(service) => TicketStore::check_service(store.vault_root(), service, false),
            None => Ok(()),
        }
    }
}

/// Queues the ticket in one write, so the guard reads the status it replaces; the status left,
/// when there was a transition.
pub(super) fn queue_for_manual_start(
    store: &TicketStore,
    key: &str,
    force: bool,
    overrides: &StartOverrides,
) -> anyhow::Result<Option<Status>> {
    store.update(key, |ticket, _, _| {
        let from = ticket.status;
        let transition = manual_start_needs_transition(from) && !is_to_test_in_progress(ticket);
        if transition {
            model::guard(from, Status::Queued, Actor::Human, force)?;
        }
        overrides.apply(ticket);
        if transition {
            ticket.status = Status::Queued;
        }
        ticket.autopilot.manual_priority = Some(true);
        Ok(transition.then_some(from))
    })
}

/// Manual dispatch of one ticket: `force` reaches [`model::guard`] and the forced tick without
/// bypassing one session per project; validated `overrides` persist only after the guard passes.
pub(super) fn manual_start_ticket(
    app: &Arc<App>,
    store: &TicketStore,
    key: &str,
    force: bool,
    overrides: &StartOverrides,
) -> anyhow::Result<StartOutcome> {
    let (current, _, _) = store.get(key)?;
    let from = current.status;
    let transition = manual_start_needs_transition(from) && !is_to_test_in_progress(&current);
    if transition {
        model::guard(from, Status::Queued, Actor::Human, force)?;
    }
    if let Some(service) = &overrides.service {
        store.move_to_service(key, service)?;
    }
    if let Some(from) = queue_for_manual_start(store, key, force, overrides)? {
        ledger::append(
            store.vault_root(),
            &Event::new(key, Some(from), Status::Queued, Actor::Human)
                .with_reason(MANUAL_START_REASON.to_string()),
        );
    }
    let report = if force {
        app.dispatcher.tick_local_forced(MANUAL_START_REASON, key)
    } else {
        app.dispatcher.tick_local(MANUAL_START_REASON)
    };

    let outcome = DispatchReport::deserialize(&report).unwrap_or_default();
    if outcome.launched.iter().any(|launched| launched == key) {
        return Ok(StartOutcome::Ok(report));
    }

    if !force && outcome.mode.as_deref() == Some("paused") {
        return Ok(StartOutcome::Refused {
            status: STATUS_LOCKED,
            message:
                "dispatcher paused: the start is recorded and runs when the dispatcher resumes"
                    .to_string(),
        });
    }

    if let Some(entry) = outcome.skipped.into_iter().find(|entry| entry.key == key) {
        let reason = entry.reason;
        if matches!(
            AdoptionReason::from_label(&reason),
            Some(AdoptionReason::Adopted | AdoptionReason::AdoptedMerged)
        ) {
            return Ok(StartOutcome::Ok(report));
        }
        return Ok(StartOutcome::Refused {
            status: STATUS_CONFLICT,
            message: format!("start refused: {reason}"),
        });
    }

    Ok(StartOutcome::Ok(report))
}
