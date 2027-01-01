use serde::{Deserialize, Serialize};

aidp_util::string_enum! {
    /// Whether a policy decides (`enforce`) or only reports what it would decide (`observe`).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
    pub enum PolicyMode {
        #[default]
        Enforce = "enforce",
        Observe = "observe",
    }
}
