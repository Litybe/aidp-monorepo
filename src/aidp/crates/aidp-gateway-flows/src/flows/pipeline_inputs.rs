//! The inputs a flow pipeline step hands its run: the ticket's demand and depth, who publishes
//! the branch, then the step's `with`, then the ticket key as `feature`.

use super::registry::with_as_object;
use crate::models::ticket_snapshot::TicketSnapshot;
use aidp_core::models::constants::run_inputs::{
    INPUT_FEATURE, INPUT_PROMPT, INPUT_ROUTE, INPUT_TRACK,
};
use aidp_flows::model::PUBLISH_BLOCK;
use aidp_flows::{machine::OUTPUT_REPORT, FlowState};
use aidp_gateway_base::models::constants::flow_inputs::{
    INPUT_PUBLISH, PROMPT_SEPARATOR, PUBLISH_BY_HOST, WITH_REPORT_FROM,
};
use aidp_tickets::model::Source;
use aidp_tickets::plan::ISSUE_INPUT as INPUT_ISSUE;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

fn non_blank(text: Option<&str>) -> Option<&str> {
    text.map(str::trim).filter(|text| !text.is_empty())
}

/// Path of the report the step's `with.report_from` names: the stored report of that human step.
pub fn report_path<'a>(state: &'a FlowState, with: &BTreeMap<String, Value>) -> Option<&'a str> {
    let step = with.get(WITH_REPORT_FROM)?.as_str()?;
    state.steps.get(step)?.outputs.get(OUTPUT_REPORT)?.as_str()
}

/// A GitHub mirror runs in issue mode, a local ticket in prompt mode on its body or summary; a `report`
/// heads the prompt, a flow with a `publish` block adds `publish: host`, and the step's `with` wins.
pub fn build(
    state: &FlowState,
    body: Option<&str>,
    report: Option<&str>,
    with: &BTreeMap<String, Value>,
    label_prefix: &str,
) -> Map<String, Value> {
    let mut inputs = Map::new();
    let ticket = TicketSnapshot::of(&state.ticket);
    let mut demand = None;
    match ticket.source {
        Some(Source::Github) => {
            inputs.insert(INPUT_ISSUE.to_string(), json!(issue_number(state)));
        }
        _ => {
            demand = non_blank(body)
                .or_else(|| non_blank(ticket.description.as_deref()))
                .or_else(|| non_blank(ticket.summary.as_deref()));
        }
    }
    let prompt = match (non_blank(report), demand) {
        (Some(report), Some(demand)) => Some(format!("{report}{PROMPT_SEPARATOR}{demand}")),
        (Some(report), None) => Some(report.to_string()),
        (None, demand) => demand.map(str::to_string),
    };
    if let Some(prompt) = prompt {
        inputs.insert(INPUT_PROMPT.to_string(), json!(prompt));
    }
    if let Some(track) = ticket.track {
        inputs.insert(INPUT_TRACK.to_string(), json!(track.as_str()));
    }
    if let Some(route) = aidp_tickets::ticket_route::route_of_value(&state.ticket, label_prefix) {
        inputs.insert(INPUT_ROUTE.to_string(), json!(route.as_str()));
    }
    if let Some(base) = ticket
        .github
        .and_then(|github| github.base_branch)
        .filter(|base| !base.trim().is_empty())
    {
        inputs.insert("base_branch".to_string(), json!(base));
    }
    if state.def.blocks.contains_key(PUBLISH_BLOCK) {
        inputs.insert(INPUT_PUBLISH.to_string(), json!(PUBLISH_BY_HOST));
    }
    inputs.extend(with_as_object(with));
    inputs.remove(WITH_REPORT_FROM);
    inputs.insert(INPUT_FEATURE.to_string(), json!(state.key));
    inputs
}

/// The GitHub issue number of a mirror: the `github.number` of its frontmatter, else the number
/// after the last `-` of its key (`GH-12`).
fn issue_number(state: &FlowState) -> String {
    TicketSnapshot::of(&state.ticket)
        .github
        .and_then(|github| github.number)
        .map(|number| number.to_string())
        .unwrap_or_else(|| {
            let key = ticket_key(state);
            key.rsplit('-').next().unwrap_or(key).to_string()
        })
}

/// The business ticket identity, kept separate from the flow execution's workspace key.
pub fn ticket_key(state: &FlowState) -> &str {
    state
        .ticket
        .get(aidp_gateway_base::models::constants::flow_execution::TICKET_KEY)
        .and_then(Value::as_str)
        .unwrap_or(&state.key)
}

#[cfg(test)]
#[path = "../../tests/unit/pipeline_inputs_tests.rs"]
mod tests;
