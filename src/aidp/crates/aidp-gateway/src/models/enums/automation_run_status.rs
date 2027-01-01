use serde::Serialize;

aidp_util::string_enum! {
    /// `AutomationRun.status`; `started` until the session it launched or queued settles.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
    pub enum AutomationRunStatus {
        Started = "started",
        Done = "done",
        Failed = "failed",
        Cancelled = "cancelled",
        Skipped = "skipped",
    }
}
