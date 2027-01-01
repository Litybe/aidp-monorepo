use serde::{Deserialize, Serialize};

aidp_util::string_enum! {
    /// Status a sub-agent reply envelope reports.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
    pub enum EnvelopeStatus {
        Completed = "completed",
        NeedsReview = "needs_review",
        Blocked = "blocked",
        Failed = "failed",
        #[default]
        #[serde(other)]
        Unknown = "unknown",
    }
}

impl EnvelopeStatus {
    /// Parses a wire value, mapping anything unrecognised to `Unknown`.
    pub fn parse(raw: &str) -> Self {
        Self::from_label(raw).unwrap_or(Self::Unknown)
    }

    /// True for a reply whose stage counts as having succeeded.
    pub const fn is_success(&self) -> bool {
        matches!(self, Self::Completed | Self::NeedsReview)
    }
}
