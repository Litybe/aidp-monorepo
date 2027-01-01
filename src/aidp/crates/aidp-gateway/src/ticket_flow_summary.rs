//! The `flowSummary` field of the ticket routes: the most recent active flow of a ticket.

use crate::models::flow_summary::FlowSummary;
use crate::models::ticket_view::TicketView;
use aidp_gateway_flows::flows::pipeline_inputs::ticket_key;
use aidp_gateway_flows::flows::FlowEngine;
use aidp_gateway_flows::models::IndexEntry;
use std::collections::HashMap;
use std::sync::Arc;

/// The summary of a flow state.
pub fn summarize(state: &aidp_flows::FlowState) -> FlowSummary {
    let step = state
        .current
        .as_ref()
        .and_then(|current| state.steps.get(current));
    FlowSummary {
        flow_key: state.key.clone(),
        status: state.status,
        phase: step.and_then(|s| s.phase.clone()),
        step_id: state.current.clone(),
        iteration: step.map_or(0, |s| s.iteration),
        started_at: state.started_at.clone(),
        step_reason: step.and_then(|s| s.reason.clone()),
    }
}

/// The newest non-terminal flow of each ticket key among `entries`, given newest first.
fn active_by_ticket(engine: &FlowEngine, entries: Vec<IndexEntry>) -> HashMap<String, FlowSummary> {
    let mut found = HashMap::new();
    for entry in entries {
        if entry.status.is_terminal() {
            continue;
        }
        let Ok(state) = engine.get(&entry.key) else {
            continue;
        };
        found
            .entry(ticket_key(&state).to_string())
            .or_insert_with(|| summarize(&state));
    }
    found
}

/// Sets `flowSummary` on every ticket view of a list; `null` when it has no active flow.
pub fn attach_list(engine: Option<&Arc<FlowEngine>>, views: &mut [TicketView<'_>]) {
    let found = engine
        .map(|e| active_by_ticket(e, e.list_active()))
        .unwrap_or_default();
    for view in views {
        set(view, &found);
    }
}

/// Sets `flowSummary` on one ticket view.
pub fn attach_one(engine: Option<&Arc<FlowEngine>>, view: &mut TicketView<'_>) {
    let found = engine
        .map(|e| active_by_ticket(e, e.list_active_naming(&view.ticket.key)))
        .unwrap_or_default();
    set(view, &found);
}

fn set(view: &mut TicketView<'_>, found: &HashMap<String, FlowSummary>) {
    view.flow_summary = Some(found.get(&view.ticket.key).cloned());
}

#[cfg(test)]
#[path = "../tests/unit/ticket_flow_summary_tests.rs"]
mod tests;
