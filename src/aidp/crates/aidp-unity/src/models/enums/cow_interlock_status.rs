use serde::{Deserialize, Serialize};

aidp_util::string_enum! {
    /// Result of the Unity Editor file-lock rename probe.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub enum CowInterlockStatus {
        Closed = "closed",
        Busy = "busy",
        Unavailable = "unavailable",
    }
}
