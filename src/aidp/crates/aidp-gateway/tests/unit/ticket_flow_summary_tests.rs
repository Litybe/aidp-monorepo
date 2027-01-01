//! `flowSummary` of the ticket routes: the step fields of a flow, `null` without an active flow.

use super::{attach_list, attach_one, set, summarize};
use crate::models::ticket_view::TicketView;
use crate::ticket_sync::ticket_view;
use aidp_flows::{FlowDef, FlowState, FlowStatus, StepState, StepStatus};
use aidp_tickets::model::{Source, Ticket};
use serde_json::{json, Value};
use std::collections::HashMap;

fn state() -> FlowState {
    let mut state = FlowState::new("GH-7", FlowDef::default());
    state.status = FlowStatus::WaitingHuman;
    state.current = Some("review".to_string());
    state.started_at = Some("2026-11-06T10:00:00Z".to_string());
    state.steps.insert(
        "review".to_string(),
        StepState {
            status: StepStatus::default(),
            iteration: 2,
            phase: Some("code".to_string()),
            ..StepState::default()
        },
    );
    state
}

#[test]
fn summary_carries_the_current_step() {
    assert_eq!(
        serde_json::to_value(summarize(&state())).unwrap(),
        json!({
            "flowKey": "GH-7",
            "status": "waiting_human",
            "phase": "code",
            "stepId": "review",
            "iteration": 2,
            "startedAt": "2026-11-06T10:00:00Z",
            "stepReason": null,
        })
    );
}

#[test]
fn a_flow_without_a_current_step_has_null_phase() {
    let mut idle = state();
    idle.current = None;
    let summary = serde_json::to_value(summarize(&idle)).unwrap();
    assert_eq!(summary["phase"], Value::Null);
    assert_eq!(summary["stepId"], Value::Null);
    assert_eq!(summary["iteration"], 0);
}

fn ticket(key: &str) -> Ticket {
    Ticket::new(key, Source::Local, "s", "code", chrono::Utc::now())
}

fn shown(view: &TicketView<'_>) -> Value {
    serde_json::to_value(view).unwrap()
}

#[test]
fn a_ticket_gets_its_flow_or_null() {
    let found = HashMap::from([("GH-7".to_string(), summarize(&state()))]);
    let (first, second) = (ticket("GH-7"), ticket("GH-8"));
    let mut with = ticket_view(&first);
    let mut without = ticket_view(&second);
    assert!(shown(&with).get("flowSummary").is_none());
    set(&mut with, &found);
    set(&mut without, &found);
    assert_eq!(shown(&with)["flowSummary"]["flowKey"], "GH-7");
    assert_eq!(shown(&without).get("flowSummary"), Some(&Value::Null));
}

#[test]
fn without_a_flow_engine_every_ticket_is_null() {
    let tickets = [ticket("GH-1"), ticket("GH-2")];
    let mut views: Vec<_> = tickets.iter().map(ticket_view).collect();
    attach_list(None, &mut views);
    assert!(views
        .iter()
        .all(|view| shown(view).get("flowSummary") == Some(&Value::Null)));
    attach_one(None, &mut views[0]);
    assert_eq!(shown(&views[0]).get("flowSummary"), Some(&Value::Null));
}
