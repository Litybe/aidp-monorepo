use super::{RuleOutcome, SeatOutcome};
use crate::models::constants::ai_reviewer::LEGACY_APPROVES_KEY;
use crate::models::enums::{PolicyCheck, PolicyMode};
use serde::ser::SerializeStruct;
use serde::{Serialize, Serializer};

/// What a policy decides on a pull request. `auto_merge` is the only field that authorizes a
/// merge without a person; `ai_reviewer_approves` is what an enforced policy would decide,
/// serialized with its legacy twin of the same value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicyDecision {
    pub mode: PolicyMode,
    pub check: PolicyCheck,
    pub ai_reviewer_approves: bool,
    pub auto_merge: bool,
    pub title: String,
    pub rules: Vec<RuleOutcome>,
    pub seats: Vec<SeatOutcome>,
    pub uncovered: Vec<String>,
    pub protected: Vec<String>,
}

impl PolicyDecision {
    /// The decision when no policy could be evaluated: nothing is approved and nothing merges.
    pub fn undecided(check: PolicyCheck, title: &str) -> Self {
        Self {
            mode: PolicyMode::default(),
            check,
            ai_reviewer_approves: false,
            auto_merge: false,
            title: title.to_string(),
            rules: Vec::new(),
            seats: Vec::new(),
            uncovered: Vec::new(),
            protected: Vec::new(),
        }
    }
}

impl Serialize for PolicyDecision {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut out = serializer.serialize_struct("PolicyDecision", 10)?;
        out.serialize_field("mode", &self.mode)?;
        out.serialize_field("check", &self.check)?;
        out.serialize_field("ai_reviewer_approves", &self.ai_reviewer_approves)?;
        out.serialize_field(LEGACY_APPROVES_KEY, &self.ai_reviewer_approves)?;
        out.serialize_field("auto_merge", &self.auto_merge)?;
        out.serialize_field("title", &self.title)?;
        out.serialize_field("rules", &self.rules)?;
        out.serialize_field("seats", &self.seats)?;
        out.serialize_field("uncovered", &self.uncovered)?;
        out.serialize_field("protected", &self.protected)?;
        out.end()
    }
}
