use serde::{Deserialize, Serialize};

aidp_util::string_enum! {
    /// Reasoning effort a stage's sub-agent is dispatched with.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub enum EffortLevel {
        Low = "low",
        Medium = "medium",
        High = "high",
        Xhigh = "xhigh",
        Max = "max",
    }
}
