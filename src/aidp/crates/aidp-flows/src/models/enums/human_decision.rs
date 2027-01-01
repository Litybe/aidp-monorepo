use serde::{Deserialize, Serialize};

aidp_util::string_enum! {
    /// A decision a human can take on a waiting step.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub enum HumanDecision {
        Approve = "approve",
        Reject = "reject",
        Click = "click",
        Ok = "ok",
        Ko = "ko",
    }
}

impl HumanDecision {
    /// True for the decisions that count as a positive outcome.
    pub fn is_ok(self) -> bool {
        matches!(self, Self::Approve | Self::Click | Self::Ok)
    }
}
