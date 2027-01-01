use serde::{Deserialize, Serialize};

aidp_util::string_enum! {
    /// Why a flow moved or blocked a ticket, as journaled and shown.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub enum FlowTicketReason {
        /// The dispatcher started the flow for the ticket.
        Started = "flow-started",
        /// The flow's progress moved the ticket status.
        #[serde(alias = "ticket-delivery flow")]
        StatusSync = "flow-progress",
        /// The flow escalated and blocked the ticket.
        Escalated = "flow escalated",
        /// The flow failed and blocked the ticket.
        Failed = "flow failed",
        /// The ticket reached its token ceiling and the human refused to continue.
        Budget = "budget",
    }
}
