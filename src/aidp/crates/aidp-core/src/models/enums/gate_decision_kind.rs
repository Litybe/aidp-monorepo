//! Outcome of a gate.

use serde::{Deserialize, Serialize};

aidp_util::string_enum! {
    /// Outcome of a gate: `approve`, `revise` and `abort` are persisted, `pending` is only echoed.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub enum GateDecisionKind {
        Approve = "approve",
        Revise = "revise",
        Abort = "abort",
        Pending = "pending",
    }
}
