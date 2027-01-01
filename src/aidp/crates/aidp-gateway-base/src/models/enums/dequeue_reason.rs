use serde::{Deserialize, Serialize};

aidp_util::string_enum! {
    /// The `reason` of a `session.dequeued` event.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub enum DequeueReason {
        Cancelled = "cancelled",
        Failed = "failed",
        Started = "started",
    }
}
