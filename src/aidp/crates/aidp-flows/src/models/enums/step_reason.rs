use serde::{Deserialize, Serialize};

aidp_util::string_enum! {
    /// Why a step ended the way it did. Stable machine-read value.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub enum StepReason {
        WhenFalse = "when-false",
        SkipOn = "skip-on",
        ManualSkip = "manual-skip",
        ActionSkipped = "action-skipped",
        ActionWaiting = "action-waiting",
        ExpressionError = "expression-error",
        TechnicalError = "technical-error",
        BusinessError = "business-error",
        Orphaned = "orphaned",
        Budget = "budget",
        MaxIterations = "max-iterations",
        RunStatus = "run-status",
        PipelineFailed = "pipeline-failed",
        Aborted = "aborted",
        Rejected = "rejected",
        /// A pipeline step waits for a human because its ticket reached its token ceiling.
        TicketBudget = "ticket-budget",
        /// A top-level step before the entry a run was started from by hand.
        Forced = "forced",
        /// A run reached its end while its last merge had reported a conflict.
        MergeNotDone = "merge-not-done",
        /// A running pipeline step waits for the answer to a question its agent asked. Its session keeps its slot.
        AgentQuestion = "agent-question",
    }
}
