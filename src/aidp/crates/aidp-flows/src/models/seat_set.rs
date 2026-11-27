use serde::{Deserialize, Serialize};

/// Seats a rule asks for: `count` distinct accounts taken from the people list `from`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeatSet {
    pub count: u32,
    pub from: Vec<String>,
}
