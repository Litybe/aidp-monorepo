use aidp_gateway_base::models::enums::session_status::SessionStatus;
use serde::{Deserialize, Serialize};

/// The state of the session machine: its status and whether it was already resumed once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionMachineState {
    pub status: SessionStatus,
    pub resumed: bool,
}
