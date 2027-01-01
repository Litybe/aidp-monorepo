//! Complexity bucket of a stage.

use serde::{Deserialize, Serialize};

aidp_util::string_enum! {
    /// Deterministic complexity bucket of a stage.
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
    pub enum ComplexityBucket {
        Small = "small",
        #[default]
        Medium = "medium",
        Large = "large",
    }
}
