pub const REJECTED_DETAIL: &str = "rejected by";
pub const REJECTED_SKIP_REFUSAL: &str =
    "rejected steps require a new human decision; retry instead of skipping";
pub const NOT_CURRENT_DETAIL: &str = "is not the current step of the run";
pub const NOT_ACTIONABLE_DETAIL: &str = "cannot be retried or skipped in its status";
pub const HUMAN_GATE_SKIP_REFUSAL: &str =
    "a human step that precedes a merge or a deployment is never skipped: approve or reject it";
