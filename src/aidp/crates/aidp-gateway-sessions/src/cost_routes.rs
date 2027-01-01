//! The cost routes' glue: the ticket and run lookups `ticket_cost` leaves to its callers.
//! Behind `GET /api/usage?groupBy=ticket|model|stage|route`, `GET /api/tickets/:key/cost`
//! and `GET /api/cost/anomalies`.

use crate::models::enums::cost_group::CostGroup;
use crate::models::ticket_cost_brief::TicketCostBrief;
use crate::run_costs::RunCosts;
use crate::sessions::{RateLimitInfo, SessionRecord};
use crate::ticket_cost::{
    aggregate_contextual, anomalies, run_of, ticket_cost, ticket_of, ticket_totals, AnomalyReport,
    CostContext, TicketCost,
};
use crate::usage::{in_range, UsageReport};
use aidp_tickets::models::enums::BudgetRoute;
use aidp_tickets::store::{or_warn, TicketStore};
use aidp_tickets::ticket_route::{route_of_template, route_of_ticket};
use std::borrow::Borrow;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;

/// The route of a run from its `route` input and its pipeline id.
pub(crate) fn route_of_parts(route_input: Option<&str>, pipeline_id: &str) -> Option<String> {
    route_input
        .and_then(BudgetRoute::parse)
        .or_else(|| route_of_template(pipeline_id))
        .map(|route| route.as_str().to_string())
}

/// The route of the first record of ticket `key` whose template tells one.
pub(crate) fn template_route_of<I>(records: I, key: &str) -> Option<String>
where
    I: IntoIterator,
    I::Item: Borrow<SessionRecord>,
{
    records.into_iter().find_map(|record| {
        let record = record.borrow();
        (ticket_of(record) == Some(key))
            .then(|| record.template_id.as_deref().and_then(route_of_template))
            .flatten()
            .map(|route| route.as_str().to_string())
    })
}

/// The route name of a ticket: its note when the vault has one, else the route of its latest
/// run in the index, else `fallback` (its sessions' template).
pub(crate) fn route_of_key_in(
    index: &RunCosts,
    store: Option<&TicketStore>,
    key: &str,
    fallback: impl FnOnce() -> Option<String>,
) -> Option<String> {
    let from_note = store
        .and_then(|store| {
            let (ticket, _, _) = store.get(key).ok()?;
            route_of_ticket(&ticket, &store.config().github.label_prefix)
        })
        .map(|route| route.as_str().to_string());
    from_note.or_else(|| index.route_of(key)).or_else(fallback)
}

/// What one pass over the sessions in range tells the route and stage lookups.
#[derive(Default)]
struct RangeFacts {
    runs: HashSet<(String, String)>,
    tickets: BTreeSet<String>,
    template_routes: HashMap<String, String>,
}

fn range_facts<I>(records: I, from: Option<&str>, to: Option<&str>) -> RangeFacts
where
    I: IntoIterator,
    I::Item: Borrow<SessionRecord>,
{
    let mut facts = RangeFacts::default();
    for record in records {
        let record = record.borrow();
        if !in_range(&record.started_at, from, to) {
            continue;
        }
        let Some(ticket) = ticket_of(record) else {
            continue;
        };
        if let Some(run) = run_of(record) {
            facts.runs.insert((ticket.to_string(), run.to_string()));
        }
        if !facts.template_routes.contains_key(ticket) {
            if let Some(route) = record.template_id.as_deref().and_then(route_of_template) {
                facts
                    .template_routes
                    .insert(ticket.to_string(), route.as_str().to_string());
            }
        }
        facts.tickets.insert(ticket.to_string());
    }
    facts
}

/// The route of every run that has a session in range, read from the run index.
fn run_routes(facts: &RangeFacts, index: &RunCosts) -> HashMap<String, String> {
    facts
        .runs
        .iter()
        .filter_map(|(ticket, run)| Some((run.clone(), index.route_of_run(ticket, run)?)))
        .collect()
}

/// `GET /api/usage` for the groupings that read tickets, stages or routes. `records` is read
/// twice at most (once for the lookups, once to aggregate), never collected.
pub fn usage_report<R>(
    records: R,
    from: Option<&str>,
    to: Option<&str>,
    group_by: &str,
    vault: Option<&Path>,
) -> UsageReport
where
    R: IntoIterator + Copy,
    R::Item: Borrow<SessionRecord>,
{
    let mut context = CostContext::default();
    let group = CostGroup::from_label(group_by);
    if matches!(group, Some(CostGroup::Stage | CostGroup::Route)) {
        let index = RunCosts::open(vault);
        let facts = range_facts(records, from, to);
        if group == Some(CostGroup::Route) {
            context.run_routes = run_routes(&facts, &index);
        }
        let store = vault
            .filter(|_| group == Some(CostGroup::Route))
            .and_then(|vault| TicketStore::open(vault).ok());
        for key in &facts.tickets {
            if group == Some(CostGroup::Stage) {
                context.stages.insert(key.clone(), index.stage_rows(key));
            } else if let Some(route) = route_of_key_in(&index, store.as_ref(), key, || {
                facts.template_routes.get(key).cloned()
            }) {
                context.routes.insert(key.clone(), route);
            }
        }
    }
    aggregate_contextual(records, from, to, group_by, &context)
}

/// `GET /api/tickets/:key/cost`, `None` when no session and no note know the ticket.
pub fn ticket_cost_report(
    key: &str,
    records: &[SessionRecord],
    vault: Option<&Path>,
    rate_limit: Option<&RateLimitInfo>,
) -> Option<TicketCost> {
    let has_sessions = records.iter().any(|record| ticket_of(record) == Some(key));
    let store = vault.and_then(|vault| TicketStore::open(vault).ok());
    let has_note = store.as_ref().is_some_and(|store| store.get(key).is_ok());
    if !has_sessions && !has_note {
        return None;
    }
    let index = RunCosts::open(vault);
    let stages = index.stage_rows(key);
    let route = route_of_key_in(&index, store.as_ref(), key, || {
        template_route_of(records, key)
    });
    let mut report = ticket_cost(key, records, &stages, route, rate_limit);
    if let Some(vault) = vault {
        let (budget, pixellab) = crate::ticket_ceiling::report(vault, key, records);
        report.budget = Some(budget);
        report.pixellab = Some(pixellab);
    }
    Some(report)
}

/// `GET /api/tickets/costs`: the dollars and the tokens of each ticket, in one pass over the
/// sessions. `keys` limits the answer; a ticket no session and no note knows is left out.
pub fn ticket_costs_report<I>(
    records: I,
    vault: Option<&Path>,
    keys: Option<&[String]>,
) -> BTreeMap<String, TicketCostBrief>
where
    I: IntoIterator,
    I::Item: Borrow<SessionRecord>,
{
    let wanted: Option<HashSet<&str>> = keys.map(|keys| keys.iter().map(String::as_str).collect());
    let mut costs = ticket_totals(records, wanted.as_ref());
    let noted: Vec<String> = vault
        .and_then(|vault| TicketStore::open(vault).ok())
        .map(|store| match keys {
            Some(keys) => or_warn(store.statuses_of(keys)).into_keys().collect(),
            None => or_warn(store.all_keys()),
        })
        .unwrap_or_default();
    for key in noted {
        if wanted
            .as_ref()
            .is_none_or(|wanted| wanted.contains(key.as_str()))
        {
            costs.entry(key).or_default();
        }
    }
    costs
}

/// `GET /api/cost/anomalies`.
pub fn anomaly_report<I>(records: I, from: Option<&str>, to: Option<&str>) -> AnomalyReport
where
    I: IntoIterator,
    I::Item: Borrow<SessionRecord>,
{
    anomalies(records, from, to)
}

#[cfg(test)]
#[path = "../tests/unit/cost_routes_tests.rs"]
mod tests;
