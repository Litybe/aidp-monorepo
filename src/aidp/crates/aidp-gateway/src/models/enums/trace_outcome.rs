use serde::Serialize;

aidp_util::string_enum! {
    /// `TraceStep.outcome`.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
    pub enum TraceOutcome {
        Matched = "matched",
        Rejected = "rejected",
        Passed = "passed",
        Blocked = "blocked",
        Rendered = "rendered",
        Planned = "planned",
        Skipped = "skipped",
        Pending = "pending",
        NotApplicable = "na",
    }
}
