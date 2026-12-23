use serde::{Deserialize, Serialize};

/// Input and output token prices reported for a model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ModelUpdatePrice {
    pub input: f64,
    pub output: f64,
}
