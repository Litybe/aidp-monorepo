use std::fmt;

const NEEDS_REFINE: &str = "needs-refine";
const NEEDS_ROUTING: &str = "needs-routing";
const SKIP: &str = "skip";
const NOT_READY: &str = "not-ready";
const PR_CLOSED: &str = "pr-closed";
const GATE_PREFIX: &str = "gate:";
const LABEL_PREFIX: &str = "label:";

/// The `autopilot.blocked_reason` values the code tells apart; any other stored text is free.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlockedReason {
    /// The issue has no acceptance criterion.
    NeedsRefine,
    /// No service can take the ticket.
    NeedsRouting,
    /// The issue carries the skip label.
    Skip,
    /// The issue waits for the ready label.
    NotReady,
    /// The PR was closed without a merge.
    PrClosed,
    /// A gate of the named stage waits for an answer.
    Gate(String),
    /// The ticket is handed to the named state label.
    Label(String),
}

impl BlockedReason {
    /// The variant `text` spells, `None` for a free text.
    pub fn parse(text: &str) -> Option<Self> {
        if let Some(stage) = text.strip_prefix(GATE_PREFIX) {
            return Some(Self::Gate(stage.to_string()));
        }
        if let Some(label) = text.strip_prefix(LABEL_PREFIX) {
            return Some(Self::Label(label.to_string()));
        }
        match text {
            NEEDS_REFINE => Some(Self::NeedsRefine),
            NEEDS_ROUTING => Some(Self::NeedsRouting),
            SKIP => Some(Self::Skip),
            NOT_READY => Some(Self::NotReady),
            PR_CLOSED => Some(Self::PrClosed),
            _ => None,
        }
    }

    /// Whether the stored `reason` spells this variant.
    pub fn is(&self, reason: Option<&str>) -> bool {
        reason.and_then(Self::parse).as_ref() == Some(self)
    }
}

impl fmt::Display for BlockedReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NeedsRefine => f.write_str(NEEDS_REFINE),
            Self::NeedsRouting => f.write_str(NEEDS_ROUTING),
            Self::Skip => f.write_str(SKIP),
            Self::NotReady => f.write_str(NOT_READY),
            Self::PrClosed => f.write_str(PR_CLOSED),
            Self::Gate(stage) => write!(f, "{GATE_PREFIX}{stage}"),
            Self::Label(label) => write!(f, "{LABEL_PREFIX}{label}"),
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/blocked_reason_tests.rs"]
mod blocked_reason_tests;
