use crate::pixellab_usage::RunPixellabUsage;
use serde::{Deserialize, Serialize};

/// The `pixellab` block of `GET /api/tickets/:key/cost`: the generation ceiling of the ticket.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct TicketPixellabBlock {
    pub generations: u32,
    pub limit: u32,
    pub runs: Vec<RunPixellabUsage>,
    pub spent: f64,
}
