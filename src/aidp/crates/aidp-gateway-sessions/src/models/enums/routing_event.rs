use serde::{Deserialize, Serialize};

/// Which line of the decision log a record is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RoutingEvent {
    Decision,
    Outcome,
}
