use serde::{Deserialize, Serialize};

/// Reply of `POST /api/tickets/:key/terminal`: the ticket worktree and whether a console opened.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TicketTerminalResponse {
    pub path: String,
    pub branch: String,
    pub created: bool,
    pub opened: bool,
}
