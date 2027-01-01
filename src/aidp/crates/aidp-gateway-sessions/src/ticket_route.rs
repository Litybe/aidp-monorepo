//! The route a run or a session template tells, free of any lookup.

use crate::ticket_cost::ticket_of;
use aidp_gateway_base::models::session_record::SessionRecord;
use aidp_tickets::models::enums::budget_route::BudgetRoute;
use aidp_tickets::ticket_route::route_of_template;
use std::borrow::Borrow;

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
