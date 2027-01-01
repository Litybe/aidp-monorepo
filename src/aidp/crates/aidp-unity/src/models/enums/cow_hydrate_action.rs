use serde::{Deserialize, Serialize};

aidp_util::string_enum! {
    /// Action performed by copy-on-write hydration.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub enum CowHydrateAction {
        Hydrated = "hydrated",
        Kept = "kept",
    }
}
