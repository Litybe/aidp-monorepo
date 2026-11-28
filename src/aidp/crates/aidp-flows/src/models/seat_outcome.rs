use serde::{Deserialize, Serialize};

/// How far one seat set of an applied rule is filled.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeatOutcome {
    pub count: u32,
    pub from: Vec<String>,
    pub filled: u32,
}
