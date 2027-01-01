//! Origin of the usage counters of a stage.

use serde::{Deserialize, Serialize};

aidp_util::string_enum! {
    /// Where a stage's usage counters came from.
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
    pub enum UsageSource {
        Jsonl = "jsonl",
        Budget = "budget",
        #[default]
        Unavailable = "unavailable",
    }
}
