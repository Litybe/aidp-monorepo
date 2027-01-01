use serde::{Deserialize, Serialize};

/// The `budget` block of `GET /api/tickets/:key/cost`: the token ceiling of the ticket.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TicketBudgetBlock {
    pub exceeded: bool,
    pub limit_tokens: u64,
    pub raised_to: Option<u64>,
    pub used_tokens: u64,
}
