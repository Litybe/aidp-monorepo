use super::SeatSet;
use crate::models::enums::AiReviewVerdict;

/// The `verdict` of a rule or of an override.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PolicyVerdict {
    pub ai_review: AiReviewVerdict,
    pub seats: Vec<SeatSet>,
}
