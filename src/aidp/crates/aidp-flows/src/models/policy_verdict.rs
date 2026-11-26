use super::SeatSet;
use crate::models::enums::ClaudeVerdict;

/// The `verdict` of a rule or of an override.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PolicyVerdict {
    pub claude: ClaudeVerdict,
    pub seats: Vec<SeatSet>,
}
