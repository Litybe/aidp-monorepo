aidp_util::string_enum! {
    /// Inbox kind of an entry.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
    pub enum InboxKind {
        /// A human step waiting for a decision.
        Human = "flow.human",
        /// A pull request event worth the viewer's attention.
        Attention = "pr.attention",
        /// A native run waiting at a gate.
        Gate = "gate",
        /// A persisted model update proposal waiting for a decision.
        ModelUpdate = "modelUpdate",
        /// A session that failed recently.
        Failure = "failure",
        /// An automation whose recent runs were skipped repeatedly.
        SkippedAutomation = "skippedAutomation",
        /// A running session with no pending question.
        RunningSession = "runningSession",
    }
}
