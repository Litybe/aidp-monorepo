use crate::models::constants::resource;
use serde::{Deserialize, Serialize};

macro_rules! step_reasons {
    ($($(#[$meta:meta])* $variant:ident = $text:literal),+ $(,)?) => {
        /// Why a step ended the way it did. Stored and sent as its text.
        #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(from = "String", into = "String")]
        pub enum StepReason {
            $($(#[$meta])* $variant,)+
            /// The step waits for a shared resource; holds the whole text, `resource:<name>`.
            Resource(String),
            /// A text this version does not know, kept as read.
            Other(String),
        }

        impl StepReason {
            /// The spelling of every fixed reason, in declaration order.
            pub const LABELS: &'static [&'static str] = &[$($text),+];

            /// The stored and displayed spelling.
            pub fn as_str(&self) -> &str {
                match self {
                    $(Self::$variant => $text,)+
                    Self::Resource(text) | Self::Other(text) => text,
                }
            }
        }

        impl From<String> for StepReason {
            fn from(text: String) -> Self {
                match text.as_str() {
                    $($text => Self::$variant,)+
                    other if other.starts_with(resource::REASON_PREFIX) => Self::Resource(text),
                    _ => Self::Other(text),
                }
            }
        }
    };
}

step_reasons! {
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

impl StepReason {
    /// The reason of a step waiting for the shared resource `name`.
    pub fn waiting_for(name: &str) -> Self {
        Self::Resource(format!("{}{name}", resource::REASON_PREFIX))
    }
}

impl From<StepReason> for String {
    fn from(reason: StepReason) -> Self {
        reason.as_str().to_string()
    }
}
