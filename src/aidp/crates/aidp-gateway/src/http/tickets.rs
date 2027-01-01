//! Tickets: listing, edition, manual start and transitions.

use super::*;
use crate::models::ticket_flow_request::TicketFlowRequest;
use crate::models::ticket_terminal_response::TicketTerminalResponse;
use aidp_tickets::models::constants::cli::DETAIL_PURGED_FIELD;
use aidp_tickets::models::constants::messages::DETAIL_PURGED_REFUSAL;
use aidp_tickets::models::enums::adoption_reason::AdoptionReason;
use aidp_tickets::Track;

pub(super) const NO_PROJECT_MESSAGE_PREFIX: &str = "no project for service ";
pub(super) const QUERY_INCLUDE_DONE: &str = "include_done";
pub(super) const QUERY_INCLUDE_DONE_ON: &str = "true";
pub(super) const QUERY_KEYS: &str = "keys";
pub(super) const QUERY_SERVICE: &str = "service";
pub(super) const QUERY_SOURCE: &str = "source";
pub(super) const TICKET_COST_NOT_FOUND: &str = "no session or note for this ticket";
pub(super) const SERVICE_REQUIRED_MESSAGE: &str = "service is required";
pub(super) const SERVICE_FIELD: &str = "service";
pub(super) const TEMPLATE_FIELD: &str = "template";
pub(super) const TRACK_FIELD: &str = "track";
pub(super) const FLOW_FIELD: &str = "flow";
pub(super) const SUMMARY_REQUIRED_MESSAGE: &str = "summary is required";
pub(super) const STATUS_REQUIRED_MESSAGE: &str = "status is required";
pub(super) const DISPATCHER_PAUSED_MESSAGE: &str =
    "dispatcher paused: the start is recorded and runs when the dispatcher resumes";
pub(super) const MANUAL_START_REASON: &str = "manual-start";
pub(super) const PR_REQUIRED_MESSAGE: &str = "pr (url or number) is required";
pub(super) const CANCELLED_BY_USER: &str = "cancelled-by-user";
/// Published on every manual transition, as the dispatcher does for its own.
pub(super) const EVENT_TICKET_STATUS: &str = "ticket.status";
pub(super) const REASON_SKIPPED: &str = "skipped";
pub(super) const MODE_PAUSED: &str = "paused";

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
        (Method::Get, ["tickets", crate::routes::TICKET_COSTS_SEGMENT]) => {
            let keys: Option<Vec<String>> = qs(QUERY_KEYS).map(|raw| {
                raw.split(',')
                    .map(str::trim)
                    .filter(|key| !key.is_empty())
                    .map(str::to_string)
                    .collect()
            });
            if keys.as_ref().is_some_and(Vec::is_empty) {
                return Ok(Reply::Json(STATUS_OK, json!({})));
            }
            let all = app.sessions.stream(crate::models::SessionQuery {
                tickets: keys.clone(),
                with_ticket: true,
                ..Default::default()
            });
            let report =
                crate::cost_routes::ticket_costs_report(&all, &app.vault_root, keys.as_deref());
            Reply::Json(STATUS_OK, json!(report))
        }
        (Method::Get, ["tickets", key, crate::routes::TICKET_COST_SEGMENT]) => {
            let all = app.sessions.ticket_window_records(key);
            let rate_limit = app.sessions.rate_limit();
            match crate::cost_routes::ticket_cost_report(
                key,
                &all,
                &app.vault_root,
                rate_limit.as_ref(),
            ) {
                Some(report) => Reply::Json(STATUS_OK, json!(report)),
                None => err(STATUS_NOT_FOUND, TICKET_COST_NOT_FOUND),
            }
        }
        (
            Method::Get,
            ["tickets", key, crate::routes::TICKET_COST_SEGMENT, crate::issue_cost::DETAIL_SEGMENT],
        ) => {
            let all = app.sessions.query(&crate::models::SessionQuery {
                ticket: Some(key.to_string()),
                ..Default::default()
            });
            Reply::Json(
                STATUS_OK,
                json!(crate::issue_cost::issue_cost_report(
                    &app.vault_root,
                    key,
                    &all
                )),
            )
        }
        (Method::Get, ["tickets"]) => {
            let store = ticket_store_or_503!(app);
            let status = match qs(QUERY_STATUS) {
                Some(s) => s
                    .split(',')
                    .map(str::parse::<Status>)
                    .collect::<anyhow::Result<Vec<_>>>()?,
                None => Vec::new(),
            };
            let source = match qs(QUERY_SOURCE) {
                Some(s) => Some(s.parse::<Source>()?),
                None => None,
            };
            let filter = ListFilter {
                status,
                service: qs(QUERY_SERVICE),
                source,
                archived: false,
                updated_since_ms: None,
            };
            let names_finished = filter
                .status
                .iter()
                .any(|status| matches!(status, Status::Done | Status::Cancelled));
            let include_done = qs(QUERY_INCLUDE_DONE).is_some_and(|v| v == QUERY_INCLUDE_DONE_ON);
            let mut tickets = if include_done || names_finished {
                store.list(&filter)
            } else {
                store.list_live(&filter)
            };
            order_to_test_lane(&mut tickets);
            tickets.truncate(qn(QUERY_LIMIT, 200));
            let views: Vec<Value> = tickets
                .iter()
                .map(crate::ticket_sync::ticket_view)
                .collect();
            let mut views = json!(views);
            crate::ticket_links::attach_list(&store, &tickets, &mut views);
            crate::ticket_flow_summary::attach_list(app.flows.as_ref(), &mut views);
            Reply::Json(STATUS_OK, views)
        }
        (Method::Post, ["tickets", "sync"]) => {
            let store = ticket_store_or_503!(app);
            let request = crate::ticket_sync::SyncRequest {
                source: qs(QUERY_SOURCE),
                repo: qs("repo"),
                limit: qs("limit").and_then(|v| v.parse().ok()),
                dry_run: qs("dry_run").is_some_and(|v| v == "1" || v == "true"),
            };
            match crate::ticket_sync::handle(&store, &request) {
                Ok(report) => Reply::Json(STATUS_OK, report),
                Err(e)
                    if e.downcast_ref::<crate::ticket_sync::SyncRefused>()
                        .is_some() =>
                {
                    err(STATUS_BAD_REQUEST, e)
                }
                Err(e) => api_err(e),
            }
        }
        (Method::Post, ["tickets"]) => {
            let store = ticket_store_or_503!(app);
            match create_local_ticket(&store, &body) {
                Ok(v) => Reply::Json(STATUS_OK, v),
                Err(e) => api_err(e),
            }
        }
        (Method::Get, ["tickets", key, "pr"]) => {
            let store = ticket_store_or_503!(app);
            let ticket = match store.get(key) {
                Ok((ticket, _body, _extra)) => ticket,
                Err(e) => return Ok(api_err(e)),
            };
            let Some(project) = app.projects.get(&ticket.service) else {
                return Ok(err(
                    STATUS_NOT_FOUND,
                    format!("{NO_PROJECT_MESSAGE_PREFIX}{}", ticket.service),
                ));
            };
            let project_dir = PathBuf::from(project.path);
            let refresh = qs(QUERY_REFRESH).as_deref() == Some(QUERY_REFRESH_ON);
            pr_reply(crate::prs::handle_ticket_pr_cached(
                &app.pr_status,
                &ticket,
                key,
                &project_dir,
                refresh,
            ))
        }
        (Method::Get, ["tickets", key, "worktree"]) => {
            let store = ticket_store_or_503!(app);
            match store.get(key) {
                Ok((ticket, _body, _extra)) => {
                    Reply::Json(STATUS_OK, json!(ticket_worktree(app, &store, &ticket)))
                }
                Err(e) => api_err(e),
            }
        }
        (Method::Post, ["tickets", key, "terminal"]) => {
            let store = ticket_store_or_503!(app);
            match store.get(key) {
                Ok((ticket, _body, _extra)) => {
                    let ensured = ticket_terminal(app, &store, &ticket);
                    app.route_caches.worktrees.clear();
                    match ensured {
                        Ok(response) => Reply::Json(STATUS_OK, serde_json::to_value(&response)?),
                        Err(error) => api_err(error),
                    }
                }
                Err(e) => api_err(e),
            }
        }
        (Method::Post, ["tickets", key, crate::routes::TICKET_FLOW_SEGMENT]) => {
            let Some(engine) = app.flows.as_ref() else {
                return Ok(err(STATUS_UNAVAILABLE, FLOWS_UNAVAILABLE_MESSAGE));
            };
            let store = ticket_store_or_503!(app);
            let ticket = match store.get(key) {
                Ok((ticket, _body, _extra)) => serde_json::to_value(&ticket)?,
                Err(e) => return Ok(api_err(e)),
            };
            if store.detail_purged(key) {
                return Ok(err(STATUS_CONFLICT, DETAIL_PURGED_REFUSAL));
            }
            let request = serde_json::from_value::<TicketFlowRequest>(body).unwrap_or_default();
            let reply = crate::flows::start_ticket_flow(engine, ticket, request);
            Reply::Json(reply.status, reply.body)
        }
        (Method::Get, ["tickets", key, crate::routes::TICKET_FLOW_SEGMENT]) => {
            let Some(engine) = app.flows.as_ref() else {
                return Ok(err(STATUS_UNAVAILABLE, FLOWS_UNAVAILABLE_MESSAGE));
            };
            let reply = crate::flows::read_ticket_flow(engine, key);
            Reply::Json(reply.status, reply.body)
        }
        (Method::Get, ["tickets", key]) => {
            let store = ticket_store_or_503!(app);
            match store.get(key) {
                Ok((stored, ticket_body, _extra)) => {
                    let mut ticket = crate::ticket_sync::ticket_view(&stored);
                    crate::ticket_links::attach_one(&store, &stored, &mut ticket);
                    if store.detail_purged(key) {
                        ticket[DETAIL_PURGED_FIELD] = Value::Bool(true);
                    }
                    crate::ticket_flow_summary::attach_one(app.flows.as_ref(), &mut ticket);
                    Reply::Json(STATUS_OK, json!({ "ticket": ticket, "body": ticket_body }))
                }
                Err(e) => api_err(e),
            }
        }
        (Method::Put, ["tickets", key, crate::routes::TICKET_LINKS_SEGMENT]) => {
            let store = ticket_store_or_503!(app);
            let request = match serde_json::from_value(body) {
                Ok(request) => request,
                Err(e) => return Ok(err(STATUS_BAD_REQUEST, e)),
            };
            match crate::ticket_links::put(&store, key, request) {
                Ok(view) => Reply::Json(STATUS_OK, view),
                Err(e) => match e.downcast_ref::<aidp_tickets::models::enums::LinksError>() {
                    Some(aidp_tickets::models::enums::LinksError::Cycle) => err(STATUS_CONFLICT, e),
                    Some(_) => err(STATUS_BAD_REQUEST, e),
                    None => api_err(&e),
                },
            }
        }
        (Method::Post, ["tickets", key, "start"]) => {
            let store = ticket_store_or_503!(app);
            if store.detail_purged(key) {
                return Ok(err(STATUS_CONFLICT, DETAIL_PURGED_REFUSAL));
            }
            let force = body["force"].as_bool().unwrap_or(false);
            let overrides = match StartOverrides::from_body(&body)
                .and_then(|parsed| parsed.check_service(&store).map(|()| parsed))
                .and_then(|parsed| match &parsed.flow {
                    Some(flow) => {
                        crate::manual_run::check_flow(app.sessions.configured_skill_root(), flow)
                            .map(|()| parsed)
                    }
                    None => Ok(parsed),
                }) {
                Ok(parsed) => parsed,
                Err(e) => return Ok(api_err(&e)),
            };
            match manual_start_ticket(app, &store, key, force, &overrides) {
                Ok(StartOutcome::Ok(mut v)) => {
                    crate::manual_run::attach_launch(&store, key, &mut v);
                    Reply::Json(STATUS_OK, v)
                }
                Ok(StartOutcome::Refused { status, message }) => err(status, message),
                Err(e) => err(STATUS_CONFLICT, e),
            }
        }
        (Method::Post, ["tickets", key, "adopt"]) => {
            let store = ticket_store_or_503!(app);
            let Some(reference) = serde_json::from_value::<AdoptRequest>(body)
                .ok()
                .and_then(|request| request.pr.gh_reference())
            else {
                return Ok(err(STATUS_BAD_REQUEST, PR_REQUIRED_MESSAGE));
            };
            match app.dispatcher.adopt_ticket(&store, key, &reference) {
                Ok(response) => Reply::Json(STATUS_OK, serde_json::to_value(response)?),
                Err(e) => api_err(&e),
            }
        }
        (Method::Post, ["tickets", key, "cancel"]) => {
            let store = ticket_store_or_503!(app);
            let reason = body["reason"]
                .as_str()
                .map(str::to_string)
                .unwrap_or_else(|| CANCELLED_BY_USER.to_string());
            match cancel_ticket_http(&store, &app.bus, app.flows.as_ref(), key, reason) {
                Ok(v) => Reply::Json(STATUS_OK, v),
                Err(e) => err(STATUS_CONFLICT, e),
            }
        }
        (Method::Post, ["tickets", key, "route"]) => {
            let store = ticket_store_or_503!(app);
            let Some(service) = body["service"].as_str() else {
                return Ok(err(STATUS_BAD_REQUEST, SERVICE_REQUIRED_MESSAGE));
            };
            let template = body["template"].as_str();
            match route_ticket_http(&store, key, service, template) {
                Ok(v) => Reply::Json(STATUS_OK, v),
                Err(e) => api_err(e),
            }
        }
        (Method::Post, ["tickets", key, "complexity"]) => {
            let store = ticket_store_or_503!(app);
            let size = body["complexity"].as_str();
            if size.is_some_and(|size| {
                !aidp_tickets::models::constants::complexity::COMPLEXITY_SIZES.contains(&size)
            }) {
                return Ok(err(
                    STATUS_BAD_REQUEST,
                    "complexity must be small, medium or large",
                ));
            }
            match store.update_with(key, |ticket, _, _| {
                aidp_tickets::complexity::set(ticket, size)
            }) {
                Ok((ticket, ())) => Reply::Json(STATUS_OK, json!(ticket)),
                Err(e) => api_err(e),
            }
        }
        (Method::Post, ["tickets", key, "status"]) => {
            let store = ticket_store_or_503!(app);
            let Some(status_str) = body["status"].as_str() else {
                return Ok(err(STATUS_BAD_REQUEST, STATUS_REQUIRED_MESSAGE));
            };
            let to = match status_str.parse::<Status>() {
                Ok(s) => s,
                Err(e) => return Ok(api_err(e)),
            };
            let reason = body["reason"].as_str().map(str::to_string);
            let force = body["force"].as_bool().unwrap_or(false);
            let phase = match body["phase"].as_str() {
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
            match moved.and_then(|mut v| {
                if let Some(phase) = phase {
                    apply_phase_http(&store, key, phase)?;
                    v["phase"] = json!(phase.as_str());
                }
                Ok(v)
            }) {
                Ok(v) => Reply::Json(STATUS_OK, v),
                Err(e) => err(STATUS_CONFLICT, e),
            }
        }

        (Method::Post, ["tickets", key, "force"]) => {
            let store = ticket_store_or_503!(app);
            let request: crate::models::TicketForceRequest = match serde_json::from_value(body) {
                Ok(request) => request,
                Err(error) => return Ok(err(STATUS_BAD_REQUEST, format!("invalid body: {error}"))),
            };
            match crate::ticket_force::force_ticket(
                &store,
                &app.bus,
                app.flows.as_ref(),
                key,
                &request,
            ) {
                Ok(reply) => Reply::Json(STATUS_OK, serde_json::to_value(reply)?),
                Err(e) => api_err(e),
            }
        }

        _ => err(STATUS_NOT_FOUND, ROUTE_NOT_FOUND),
    })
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
    let path = crate::worktrees::worktree_path(store.vault_root(), &repo, &ticket.key);
    let exists = path.exists();
    let modified = if exists {
        crate::worktrees::modified_count(&*aidp_core::host_runner::current(), &path)
    } else {
        0
    };
    TicketWorktree {
        path: path.display().to_string(),
        branch: crate::worktrees::branch_for(&ticket.key),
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
    let reused = crate::worktrees::reuse_existing(
        &*aidp_core::host_runner::current(),
        store.vault_root(),
        &repo,
        &ticket.key,
    );
    info!(key = %ticket.key, found = reused.is_some(), elapsed_ms = step.elapsed().as_millis() as u64, "terminal: reuse check");
    if let Some(ensured) = reused {
        crate::worktrees::complete_preparation(
            &*aidp_core::host_runner::current(),
            Path::new(&project.path),
            &ensured.workspace.path,
            &worktree_copy(app)?,
        )
        .map_err(ensure_error)?;
        return Ok(TicketTerminalResponse {
            path: ensured.workspace.path.display().to_string(),
            branch: crate::worktrees::branch_for(&ticket.key),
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
        branch: crate::worktrees::branch_for(&ticket.key),
        created: !ensured.reused,
        opened: false,
    })
}

/// Creates a local ticket from a request body, over the public store and note API,
/// as `aidp ticket new` does from its flags.
pub(super) fn create_local_ticket(store: &TicketStore, body: &Value) -> anyhow::Result<Value> {
    let service = body["service"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| anyhow!(SERVICE_REQUIRED_MESSAGE))?;
    let summary = body["summary"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| anyhow!(SUMMARY_REQUIRED_MESSAGE))?;
    let allow_unknown_service = body["allowUnknownService"].as_bool().unwrap_or(false);
    TicketStore::check_service(store.vault_root(), service, allow_unknown_service)?;

    let issue_type = match body["type"].as_str() {
        Some(s) => s.parse::<IssueType>()?,
        None => IssueType::Task,
    };
    let priority = match body["priority"].as_str() {
        Some(s) => s.parse::<Priority>()?,
        None => Priority::Medium,
    };

    let track = body[TRACK_FIELD]
        .as_str()
        .map(str::parse::<Track>)
        .transpose()?;

    let key = store.allocate_key()?;
    let template = body["template"]
        .as_str()
        .map(str::to_string)
        .or_else(|| store.routing().template_for(service).map(str::to_string));
    let epic = body["epic"].as_str().map(str::to_string);
    let labels: Vec<String> = body["labels"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();

    let raw_body = body["body"]
        .as_str()
        .map(str::to_string)
        .unwrap_or_else(|| note::default_body(&key, summary));
    let ticket_body = note::normalise_body(&raw_body);

    let now = SystemClock.now_utc();
    let mut ticket = Ticket {
        key: key.clone(),
        source: Source::Local,
        r#type: issue_type,
        summary: summary.to_string(),
        status: Status::Todo,
        priority,
        priority_rank: 0,
        service: service.to_string(),
        template,
        track,
        labels,
        components: Vec::new(),
        epic,
        assignee: None,
        created: now,
        updated: now,
        github: None,
        route: None,
        flow: None,
        milestone: None,
        autopilot: Autopilot::default(),
        tags: Vec::new(),
    };

    store.save(&mut ticket, &ticket_body, &serde_yaml::Mapping::new())?;
    ledger::append(
        store.vault_root(),
        &Event {
            ts: SystemClock.now_utc(),
            key: key.clone(),
            from: None,
            to: Status::Todo,
            actor: Actor::Cli,
            reason: None,
            session_id: None,
        },
    );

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

/// Guards, applies and journals one status transition as `Actor::Human`, mirroring
/// `aidp-tickets::cli`.
pub(super) fn transition_ticket_http(
    store: &TicketStore,
    bus: &Bus,
    key: &str,
    to: Status,
    reason: Option<String>,
    force: bool,
) -> anyhow::Result<Value> {
    let from = store.update(key, |ticket, _, _| {
        let from = ticket.status;
        model::guard(from, to, Actor::Human, force)?;
        ticket.status = to;
        Ok(from)
    })?;
    ledger::append(
        store.vault_root(),
        &Event {
            ts: SystemClock.now_utc(),
            key: key.to_string(),
            from: Some(from),
            to,
            actor: Actor::Human,
            reason: reason.clone(),
            session_id: None,
        },
    );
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
    flows: Option<&Arc<crate::flows::FlowEngine>>,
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
        let field = |name: &str| {
            body[name]
                .as_str()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_string)
        };
        Ok(Self {
            service: field(SERVICE_FIELD),
            template: field(TEMPLATE_FIELD),
            track: field(TRACK_FIELD)
                .map(|value| value.parse::<Track>())
                .transpose()?,
            flow: field(FLOW_FIELD),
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
            &Event {
                ts: SystemClock.now_utc(),
                key: key.to_string(),
                from: Some(from),
                to: Status::Queued,
                actor: Actor::Human,
                reason: Some(MANUAL_START_REASON.to_string()),
                session_id: None,
            },
        );
    }
    let report = if force {
        app.dispatcher.tick_local_forced(MANUAL_START_REASON, key)
    } else {
        app.dispatcher.tick_local(MANUAL_START_REASON)
    };

    let launched_now = report["launched"]
        .as_array()
        .is_some_and(|a| a.iter().any(|v| v.as_str() == Some(key)));
    if launched_now {
        return Ok(StartOutcome::Ok(report));
    }

    if !force && report["mode"] == json!(MODE_PAUSED) {
        return Ok(StartOutcome::Refused {
            status: STATUS_LOCKED,
            message: DISPATCHER_PAUSED_MESSAGE.to_string(),
        });
    }

    if let Some(entry) = report[REASON_SKIPPED]
        .as_array()
        .and_then(|a| a.iter().find(|e| e["key"].as_str() == Some(key)))
    {
        let reason = entry["reason"]
            .as_str()
            .unwrap_or(REASON_SKIPPED)
            .to_string();
        if matches!(
            AdoptionReason::from_wire(&reason),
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
