//! The work route (`code`, `art`, `map`, `doc`, `audio`) of a ticket, for the token ceilings and the model policy.
//! Read from the ticket's `route` field when it has one, then from a `route:<name>` label,
//! then guessed from the template id.

use crate::model::Ticket;
use crate::models::enums::BudgetRoute;
use serde_json::Value;

const LABEL_PREFIXES: [&str; 3] = ["aidp:route:", "route:", "route/"];
const ART_TEMPLATE_MARKERS: [&str; 1] = ["pixelart"];
const ART_TEMPLATE_PREFIX: &str = "art";
const MAP_TEMPLATE_PREFIX: &str = "map";
const DOC_TEMPLATE_PREFIX: &str = "doc";
const AUDIO_TEMPLATE_PREFIX: &str = "audio";
const CODE_TEMPLATE_PREFIXES: [&str; 4] = ["dev", "fix", "review", "unity"];

/// The route of `ticket`, `None` when nothing tells.
pub fn route_of_ticket(ticket: &Ticket) -> Option<BudgetRoute> {
    route_of(
        ticket.route.as_deref(),
        ticket.labels.iter().map(String::as_str),
        ticket.template.as_deref(),
    )
}

/// The route of a ticket serialized as JSON (a flow's ticket snapshot, an API answer).
pub fn route_of_value(ticket: &Value) -> Option<BudgetRoute> {
    let text = |key: &str| ticket.get(key).and_then(Value::as_str);
    let labels = ticket.get("labels").and_then(Value::as_array);
    route_of(
        text("route"),
        labels.into_iter().flatten().filter_map(Value::as_str),
        text("template"),
    )
}

/// The `route` field first, then a route label, then the template id.
fn route_of<'a>(
    route: Option<&str>,
    mut labels: impl Iterator<Item = &'a str>,
    template: Option<&str>,
) -> Option<BudgetRoute> {
    route
        .and_then(BudgetRoute::parse)
        .or_else(|| {
            labels.find_map(|label| {
                LABEL_PREFIXES
                    .iter()
                    .find_map(|prefix| label.strip_prefix(prefix))
                    .and_then(BudgetRoute::parse)
            })
        })
        .or_else(|| template.and_then(route_of_template))
}

/// The route a pipeline template id usually serves.
pub fn route_of_template(template: &str) -> Option<BudgetRoute> {
    let id = template.trim().to_ascii_lowercase();
    if ART_TEMPLATE_MARKERS
        .iter()
        .any(|marker| id.contains(marker))
        || id.starts_with(ART_TEMPLATE_PREFIX)
    {
        Some(BudgetRoute::Art)
    } else if id.starts_with(MAP_TEMPLATE_PREFIX) {
        Some(BudgetRoute::Map)
    } else if id.starts_with(DOC_TEMPLATE_PREFIX) {
        Some(BudgetRoute::Doc)
    } else if id.starts_with(AUDIO_TEMPLATE_PREFIX) {
        Some(BudgetRoute::Audio)
    } else if CODE_TEMPLATE_PREFIXES
        .iter()
        .any(|prefix| id.starts_with(prefix))
    {
        Some(BudgetRoute::Code)
    } else {
        None
    }
}

#[cfg(test)]
#[path = "../tests/unit/ticket_route_tests.rs"]
mod tests;
