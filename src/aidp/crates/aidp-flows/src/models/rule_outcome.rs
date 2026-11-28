use crate::models::constants::ai_reviewer::LEGACY_RULE_KEY;
use crate::models::enums::AiReviewVerdict;
use serde::ser::SerializeStruct;
use serde::{Serialize, Serializer};

/// What one rule did on a pull request. `note` says why a rule that matched files did not apply.
/// Serialized with `ai_review` and its legacy twin, both of the same value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleOutcome {
    pub purpose: String,
    pub files: usize,
    pub applied: bool,
    pub ai_review: Option<AiReviewVerdict>,
    pub note: Option<String>,
}

impl Serialize for RuleOutcome {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut out = serializer.serialize_struct("RuleOutcome", 6)?;
        out.serialize_field("purpose", &self.purpose)?;
        out.serialize_field("files", &self.files)?;
        out.serialize_field("applied", &self.applied)?;
        out.serialize_field("ai_review", &self.ai_review)?;
        out.serialize_field(LEGACY_RULE_KEY, &self.ai_review)?;
        out.serialize_field("note", &self.note)?;
        out.end()
    }
}
