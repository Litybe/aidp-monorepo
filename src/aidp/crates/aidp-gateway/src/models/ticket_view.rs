use crate::models::flow_summary::FlowSummary;
use aidp_tickets::model::Ticket;
use aidp_tickets::models::blocker_link::BlockerLink;
use aidp_tickets::models::milestone::Milestone;
use aidp_tickets::models::ticket_child::TicketChild;
use aidp_tickets::models::ticket_links::TicketLinks;
use serde::Serialize;

/// A ticket as the API shows it: its frontmatter, then what the routes add to it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TicketView<'a> {
    #[serde(flatten)]
    pub ticket: &'a Ticket,
    pub github_number: Option<u64>,
    pub url: Option<&'a str>,
    pub phase: &'a str,
    pub branch: Option<&'a str>,
    /// `null` for a ticket without route: the frontmatter leaves the key out, the API does not.
    #[serde(rename = "route", skip_serializing_if = "Option::is_some")]
    pub route_when_none: Option<&'a str>,
    /// Same as `route_when_none`, for `milestone`.
    #[serde(rename = "milestone", skip_serializing_if = "Option::is_some")]
    pub milestone_when_none: Option<&'a Milestone>,
    pub parent: Option<String>,
    pub blocked_by: Vec<BlockerLink>,
    pub links: &'a TicketLinks,
    /// Sub-tasks: on the view of one ticket only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub children: Option<Vec<TicketChild>>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub detail_purged: bool,
    /// Left out until a route looks the flows up, then `null` without an active one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flow_summary: Option<Option<FlowSummary>>,
}
