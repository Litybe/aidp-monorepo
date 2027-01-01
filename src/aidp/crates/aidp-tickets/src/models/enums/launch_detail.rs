use serde::{Deserialize, Serialize};

aidp_util::string_enum! {
    /// Why a launch went ahead with a warning attached.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub enum LaunchDetail {
        BlockerCycle = "blocker cycle",
    }
}
