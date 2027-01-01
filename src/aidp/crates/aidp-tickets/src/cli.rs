//! Typed entry points for every local `aidp ticket` verb.
//! Each takes an open [`TicketStore`] and returns the value the verb reports.

use crate::ledger;
use crate::model::{self, Actor, IssueType, Priority, Source, Status, Ticket};
use crate::models::archive_reply::ArchiveReply;
use crate::models::constants::cli::{DEFAULT_CANCEL_REASON, DETAIL_PURGED_FIELD, UNROUTED_SERVICE};
use crate::models::constants::messages::DETAIL_PURGED_REFUSAL;
use crate::models::enums::cli_error::CliError;
use crate::models::event::Event;
use crate::models::import_notes_reply::ImportNotesReply;
use crate::models::key_reply::KeyReply;
use crate::models::list_filter::ListFilter;
use crate::models::local_ticket::LocalTicket;
use crate::models::plan_inputs::PlanInputs;
use crate::models::route_batch_reply::RouteBatchReply;
use crate::models::show_reply::ShowReply;
use crate::models::track::Track;
use crate::models::transition_reply::TransitionReply;
use crate::note;
use crate::plan;
use crate::routing;
use crate::store::TicketStore;
use crate::transition::transition;
use aidp_core::domain_error::DomainError;
use aidp_core::render::render_value;
use aidp_core::Format;
use aidp_util::env::SKILL_ROOT_ENV;
use std::io::Read;
use std::path::{Path, PathBuf};

/// Where a new ticket's body comes from, in precedence order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BodySource {
    /// Read the body from this file.
    File(PathBuf),
    /// Use this text as the body.
    Inline(String),
    /// Read the body from standard input.
    Stdin,
    /// Generate the default body from the key and the summary.
    Template,
}

impl BodySource {
    /// Picks the source with the CLI precedence: file, then inline, then stdin.
    pub fn from_flags(file: Option<PathBuf>, inline: Option<String>, stdin: bool) -> Self {
        match (file, inline, stdin) {
            (Some(path), _, _) => Self::File(path),
            (None, Some(text), _) => Self::Inline(text),
            (None, None, true) => Self::Stdin,
            (None, None, false) => Self::Template,
        }
    }
}

/// The parameters of a new local ticket.
#[derive(Clone, Debug)]
pub struct NewTicket {
    pub service: String,
    pub summary: String,
    pub issue_type: Option<IssueType>,
    pub priority: Option<Priority>,
    pub body: BodySource,
    pub labels: Option<String>,
    pub template: Option<String>,
    pub track: Option<Track>,
    pub epic: Option<String>,
    pub allow_unknown_service: bool,
}

/// The fields `edit` may change; the body only when `body` is set.
#[derive(Clone, Debug, Default)]
pub struct TicketEdit {
    pub priority: Option<Priority>,
    pub service: Option<String>,
    pub template: Option<String>,
    pub track: Option<Track>,
    pub summary: Option<String>,
    pub labels: Option<String>,
    pub epic: Option<String>,
    pub body: Option<BodySource>,
}

/// The parameters of a `list` query.
#[derive(Clone, Debug, Default)]
pub struct ListQuery {
    pub status: Vec<Status>,
    pub service: Option<String>,
    pub source: Option<Source>,
    pub archived: bool,
    pub reason: Option<String>,
}

/// A rendered `plan`: the stdout text plus the warnings to show on stderr.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlanOutput {
    pub text: String,
    pub warnings: Vec<String>,
}

/// Creates a local ticket and returns `{key}`.
pub fn new_ticket(store: &TicketStore, params: NewTicket) -> anyhow::Result<serde_json::Value> {
    let NewTicket {
        service,
        summary,
        issue_type,
        priority,
        body,
        labels,
        template,
        track,
        epic,
        allow_unknown_service,
    } = params;
    TicketStore::check_service(store.vault_root(), &service, allow_unknown_service)?;

    let body = match body {
        BodySource::Template => None,
        source => Some(read_body(&source, "", &summary)?),
    };
    let draft = LocalTicket {
        service,
        summary,
        issue_type: issue_type.unwrap_or(IssueType::Task),
        priority: priority.unwrap_or(Priority::Medium),
        labels: labels.map(|s| split_csv(&s)).unwrap_or_default(),
        template,
        track,
        epic,
        body,
    };
    let key = store.create_local(draft, Actor::Cli)?;

    Ok(serde_json::to_value(KeyReply { key: &key })?)
}

/// Resolves a [`BodySource`] to raw text.
fn read_body(source: &BodySource, key: &str, summary: &str) -> anyhow::Result<String> {
    match source {
        BodySource::File(path) => std::fs::read_to_string(path).map_err(|cause| {
            CliError::BodyFile {
                path: path.clone(),
                cause,
            }
            .into()
        }),
        BodySource::Inline(text) => Ok(text.clone()),
        BodySource::Stdin => {
            let mut text = String::new();
            std::io::stdin()
                .read_to_string(&mut text)
                .map_err(CliError::Stdin)?;
            Ok(text)
        }
        BodySource::Template => Ok(note::default_body(key, summary)),
    }
}

/// Lists tickets in dequeue order, rendered in `fmt`.
/// An empty `Text` listing renders as the empty string.
pub fn list(store: &TicketStore, query: ListQuery, fmt: Format) -> anyhow::Result<String> {
    let ListQuery {
        status,
        service,
        source,
        archived,
        reason,
    } = query;
    let filter = ListFilter {
        status,
        service,
        source,
        archived,
        updated_since_ms: None,
    };
    let mut tickets = store.list(&filter)?;
    if let Some(want) = &reason {
        tickets.retain(|t| t.autopilot.blocked_reason.as_deref() == Some(want.as_str()));
    }

    Ok(match fmt {
        Format::Text => tickets
            .iter()
            .map(list_text_line)
            .collect::<Vec<_>>()
            .join("\n"),
        _ => render_value(fmt, &serde_json::to_value(&tickets)?)?,
    })
}

/// One `list --format text` line: key, status, priority, service, summary.
/// A `[no-template]` flag is appended when `template` is unset.
fn list_text_line(t: &Ticket) -> String {
    let flag = if t.template.is_none() {
        " [no-template]"
    } else {
        ""
    };
    format!(
        "{}\t{}\t{}\t{}\t{}{}",
        t.key,
        t.status.as_str(),
        t.priority.as_str(),
        t.service,
        t.summary,
        flag
    )
}

/// Shows one ticket: frontmatter and body, rendered in `fmt`.
pub fn show(store: &TicketStore, key: &str, fmt: Format) -> anyhow::Result<String> {
    let (ticket, body, extra) = store.get(key)?;
    let purged = store.detail_purged(key)?;
    if purged && matches!(fmt, Format::Text) {
        return Err(DomainError::Conflict(DETAIL_PURGED_REFUSAL.to_string()).into());
    }
    let mut ticket_json = serde_json::to_value(&ticket)?;
    if purged {
        ticket_json[DETAIL_PURGED_FIELD] = serde_json::Value::Bool(true);
    }
    if matches!(fmt, Format::Text) {
        return Ok(note::render(&ticket, &body, &extra));
    }
    let reply = serde_json::to_value(ShowReply {
        ticket: ticket_json,
        body,
    })?;
    Ok(match fmt {
        Format::JsonPretty => serde_json::to_string_pretty(&reply)?,
        _ => reply.to_string(),
    })
}

/// Returns a ticket's body exactly as stored: no frontmatter, no heading.
pub fn render(store: &TicketStore, key: &str) -> anyhow::Result<String> {
    let (_ticket, body, _extra) = store.get(key)?;
    if store.detail_purged(key)? {
        return Err(DomainError::Conflict(DETAIL_PURGED_REFUSAL.to_string()).into());
    }
    Ok(body)
}

/// Edits a ticket's fields (and its text when a body is given) and returns `{key}`.
/// A `service` delegates to the routing move first.
pub fn edit(
    store: &TicketStore,
    key: &str,
    changes: TicketEdit,
) -> anyhow::Result<serde_json::Value> {
    let TicketEdit {
        priority,
        service,
        template,
        track,
        summary,
        labels,
        epic,
        body: new_body,
    } = changes;
    let body_text = match &new_body {
        Some(BodySource::Template) | None => None,
        Some(source) => Some(read_body(source, key, "")?),
    };
    if let Some(new_service) = service.as_deref() {
        route_ticket(store, key, new_service, template.as_deref())?;
    }
    store.update(key, |ticket, body, _| {
        if let Some(p) = priority {
            ticket.priority = p;
        }
        if service.is_none() {
            if let Some(t) = &template {
                ticket.template = Some(t.clone());
            }
        }
        if let Some(tr) = track {
            ticket.track = Some(tr);
        }
        if let Some(s) = summary {
            ticket.summary = s;
        }
        if let Some(l) = &labels {
            ticket.labels = split_csv(l);
        }
        if let Some(e) = epic {
            ticket.epic = Some(e);
        }
        if let Some(source) = new_body {
            let text = match &body_text {
                Some(text) => text.clone(),
                None => read_body(&source, &ticket.key, &ticket.summary)?,
            };
            *body = note::normalise_body(&text);
        }
        Ok(())
    })?;
    Ok(serde_json::to_value(KeyReply { key })?)
}

/// Shared by `route` and `edit`: check the service and move the ticket.
/// Saves once more only when a template is also given.
fn route_ticket(
    store: &TicketStore,
    key: &str,
    service: &str,
    template: Option<&str>,
) -> anyhow::Result<()> {
    TicketStore::check_service(store.vault_root(), service, false)?;
    store.move_to_service(key, service)?;
    if let Some(t) = template {
        store.update(key, |ticket, _, _| {
            ticket.template = Some(t.to_string());
            Ok(())
        })?;
    }
    Ok(())
}

/// The two shapes `aidp ticket route` can take, decided by [`route_mode`].
#[derive(Debug)]
enum RouteMode {
    /// Single-ticket behaviour: `route KEY --service X`.
    One { key: String, service: String },
    /// `route --from-unrouted`: re-route the whole `unrouted/` backlog.
    FromUnrouted,
}

/// Validate the combination of `route`'s flags.
/// A pure function because the argument parser cannot express the XOR.
fn route_mode(
    key: Option<String>,
    service: Option<String>,
    from_unrouted: bool,
) -> anyhow::Result<RouteMode> {
    if from_unrouted {
        if key.is_some() || service.is_some() {
            return Err(CliError::RouteFlagsExclusive.into());
        }
        return Ok(RouteMode::FromUnrouted);
    }
    match (key, service) {
        (Some(key), Some(service)) => Ok(RouteMode::One { key, service }),
        _ => Err(CliError::RouteFlagsMissing.into()),
    }
}

/// Routes one ticket (`key` and `service`) or the whole `unrouted/` backlog.
/// Returns `{key}` or `{routed, left, keys, errors}` accordingly.
pub fn route(
    store: &TicketStore,
    key: Option<String>,
    service: Option<String>,
    template: Option<String>,
    from_unrouted: bool,
) -> anyhow::Result<serde_json::Value> {
    match route_mode(key, service, from_unrouted)? {
        RouteMode::One { key, service } => {
            route_ticket(store, &key, &service, template.as_deref())?;
            Ok(serde_json::to_value(KeyReply { key: &key })?)
        }
        RouteMode::FromUnrouted => route_from_unrouted(store),
    }
}

/// `route --from-unrouted`: re-route every `unrouted` ticket that now matches a rule.
/// Failures leave the ticket in place and count in `left`; never aborts the batch.
fn route_from_unrouted(store: &TicketStore) -> anyhow::Result<serde_json::Value> {
    let tickets = store.list(&ListFilter {
        service: Some(UNROUTED_SERVICE.to_string()),
        ..ListFilter::default()
    })?;

    let mut routed_keys: Vec<String> = Vec::new();
    let mut errors: Vec<String> = Vec::new();
    let mut left = 0usize;

    for ticket in tickets {
        let facts = routing::RouteFacts {
            key: ticket.key.clone(),
            summary: ticket.summary.clone(),
            issuetype: Some(ticket.r#type.as_str().to_string()),
            labels: ticket.labels.clone(),
            components: ticket.components.clone(),
            epic: ticket.epic.clone(),
            body: String::new(),
        };

        let Some(route) = routing::route(&facts, store.routing()) else {
            left += 1;
            continue;
        };

        if let Err(e) = TicketStore::check_service(store.vault_root(), &route.service, false) {
            errors.push(format!("{}: {e}", ticket.key));
            left += 1;
            continue;
        }

        match apply_unrouted_route(store, &ticket.key, &route) {
            Ok(()) => routed_keys.push(ticket.key.clone()),
            Err(e) => {
                errors.push(format!("{}: {e}", ticket.key));
                left += 1;
            }
        }
    }

    Ok(serde_json::to_value(RouteBatchReply {
        routed: routed_keys.len(),
        left,
        keys: routed_keys,
        errors,
    })?)
}

/// Move one `unrouted/` ticket to `route.service`, set `track` and clear the blocked reason.
/// Then transition `Blocked -> Todo` and journal it as [`transition`] does.
fn apply_unrouted_route(
    store: &TicketStore,
    key: &str,
    route: &routing::Route,
) -> anyhow::Result<()> {
    let check = |from: Status| match from {
        Status::Todo => Ok(()),
        _ => model::guard(from, Status::Todo, Actor::Cli, false),
    };
    check(store.get(key)?.0.status)?;
    route_ticket(store, key, &route.service, route.template.as_deref())?;

    let from = store.update(key, |ticket, _, _| {
        let from = ticket.status;
        check(from)?;
        ticket.track = route.track;
        ticket.autopilot.blocked_reason = None;
        ticket.status = Status::Todo;
        Ok(from)
    })?;

    if from == Status::Todo {
        return Ok(());
    }
    ledger::append(
        store.vault_root(),
        &Event::new(key, Some(from), Status::Todo, Actor::Cli),
    );

    Ok(())
}

/// Manual status transition by a human, journalled. Returns `{key, from, to}`.
pub fn status(
    store: &TicketStore,
    key: &str,
    to: Status,
    reason: Option<String>,
    force: bool,
) -> anyhow::Result<serde_json::Value> {
    human_transition(store, key, to, reason, force)
}

/// `cancel` is `status <KEY> cancelled` as a human, and always forces the transition.
/// A deliberate terminal action, so it exposes no force option of its own.
pub fn cancel(
    store: &TicketStore,
    key: &str,
    reason: Option<String>,
) -> anyhow::Result<serde_json::Value> {
    let reason = reason.unwrap_or_else(|| DEFAULT_CANCEL_REASON.to_string());
    human_transition(store, key, Status::Cancelled, Some(reason), true)
}

/// One human transition, reported as `{key, from, to}`.
fn human_transition(
    store: &TicketStore,
    key: &str,
    to: Status,
    reason: Option<String>,
    force: bool,
) -> anyhow::Result<serde_json::Value> {
    let from = transition(store, key, to, reason, Actor::Human, force)?;
    Ok(serde_json::to_value(TransitionReply {
        key,
        from: from.as_str(),
        to: to.as_str(),
    })?)
}

/// Reads the transition journal, most recent last, rendered in `fmt`.
/// An empty `Text` journal renders as the empty string.
pub fn log(
    store: &TicketStore,
    key: Option<String>,
    limit: usize,
    fmt: Format,
) -> anyhow::Result<String> {
    let events = ledger::read(store.vault_root(), key.as_deref(), limit);
    Ok(match fmt {
        Format::Text => events
            .iter()
            .map(log_text_line)
            .collect::<Vec<_>>()
            .join("\n"),
        _ => render_value(fmt, &serde_json::to_value(&events)?)?,
    })
}

/// One `log --format text` line.
fn log_text_line(e: &Event) -> String {
    let from = e.from.map(Status::as_str).unwrap_or("-");
    let reason = e
        .reason
        .as_deref()
        .map(|r| format!(" reason={r}"))
        .unwrap_or_default();
    format!(
        "{} {} {} -> {} ({}){}",
        aidp_util::time::iso_millis(e.ts),
        e.key,
        from,
        e.to.as_str(),
        e.actor.as_str(),
        reason
    )
}

/// Archives the finished tickets older than `local.archive_after_days`. Returns `{archived}`.
pub fn archive(store: &TicketStore) -> anyhow::Result<serde_json::Value> {
    let archived = store.archive_sweep()?;
    Ok(serde_json::to_value(ArchiveReply { archived })?)
}

/// Lists, and with `retry` inserts, the legacy notes whose key the database lacks; never updates a ticket.
pub fn import_notes(store: &TicketStore, retry: bool) -> anyhow::Result<serde_json::Value> {
    let outcome = crate::note_sync::sync(store.database(), store.vault_root(), retry)?;
    Ok(serde_json::to_value(ImportNotesReply {
        applied: retry,
        notes: outcome,
    })?)
}

/// The local, no-daemon preview of [`plan::plan`], rendered in `fmt`, with no running sessions.
/// A missing or unreadable skill root degrades to an empty catalog plus a warning.
pub fn plan(
    store: &TicketStore,
    skill_root: Option<&Path>,
    fmt: Format,
) -> anyhow::Result<PlanOutput> {
    let filter = ListFilter {
        status: vec![Status::Todo, Status::Queued],
        ..ListFilter::default()
    };
    let candidates = store.list(&filter)?;

    let (catalog, warnings) = template_catalog(skill_root);

    let statuses = store.statuses_of(&crate::links::blocker_keys(&candidates))?;
    let dispatch_plan = plan::plan(&PlanInputs {
        candidates: &candidates,
        running: &[],
        budget: &plan::BudgetGate::unconstrained(),
        templates: &catalog,
        cfg: &store.config().dispatcher,
        worktree_holders: None,
        lanes: Some(&plan::LaneLoad {
            statuses,
            ..plan::LaneLoad::default()
        }),
    });

    let text = match fmt {
        Format::JsonCompact | Format::Ndjson => serde_json::to_string(&dispatch_plan)?,
        Format::JsonPretty => serde_json::to_string_pretty(&dispatch_plan)?,
        Format::Text => plan_text(&dispatch_plan),
    };
    Ok(PlanOutput { text, warnings })
}

/// Loads the template catalog from `skill_root`, or an empty one with a warning.
fn template_catalog(skill_root: Option<&Path>) -> (plan::TemplateCatalog, Vec<String>) {
    match skill_root {
        Some(root) if root.is_dir() => (plan::TemplateCatalog::from_skill_root(root), Vec::new()),
        Some(root) => (
            plan::TemplateCatalog::empty(),
            vec![skill_root_unreadable_warning(&root.display().to_string())],
        ),
        None => (
            plan::TemplateCatalog::empty(),
            vec![format!(
                "aidp ticket plan: {SKILL_ROOT_ENV} is not set; using an empty template catalog"
            )],
        ),
    }
}

/// The stderr warning for an unreadable skill root.
fn skill_root_unreadable_warning(root: &str) -> String {
    format!(
        "aidp ticket plan: {SKILL_ROOT_ENV} ({root}) is not a readable directory; \
         using an empty template catalog"
    )
}

/// The `plan --format text` lines: launches first, then skipped tickets.
fn plan_text(dispatch_plan: &plan::DispatchPlan) -> String {
    let launches = dispatch_plan.launches.iter().map(|l| {
        format!(
            "{}\t{}\t{}\t{}",
            l.key,
            l.service,
            l.template,
            demand_text(&l.demand)
        )
    });
    let skipped = dispatch_plan
        .skipped
        .iter()
        .map(|(key, reason)| format!("{}\t{}", key, reason.as_str()));
    launches.chain(skipped).collect::<Vec<_>>().join("\n")
}

/// One-word-plus-detail rendering of a [`plan::Demand`] for `plan --format text`.
fn demand_text(d: &plan::Demand) -> String {
    match d {
        plan::Demand::Issue { number } => format!("issue:{number}"),
        plan::Demand::Prompt { feature, .. } => format!("prompt:{feature}"),
    }
}

fn split_csv(s: &str) -> Vec<String> {
    aidp_util::text::comma_list(s).map(str::to_string).collect()
}

#[cfg(test)]
#[path = "../tests/unit/cli_port_tests.rs"]
mod tests;
