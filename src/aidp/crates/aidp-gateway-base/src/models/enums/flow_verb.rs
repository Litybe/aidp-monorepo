aidp_util::string_enum! {
    /// Verbs of the flow routes, run-level and step-level.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
    pub enum FlowVerb {
        Pause = "pause",
        Resume = "resume",
        Abort = "abort",
        Retry = "retry",
        Skip = "skip",
        Approve = "approve",
        Reject = "reject",
        Click = "click",
        Verdict = "verdict",
    }
}
