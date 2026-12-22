//! Reasoning effort values accepted by a pipeline step's `retry_effort` field.

pub const LOW: &str = "low";
pub const MEDIUM: &str = "medium";
pub const HIGH: &str = "high";
pub const XHIGH: &str = "xhigh";
pub const MAX: &str = "max";

/// Wire values matching `aidp-core`'s `EffortLevel`.
pub const KNOWN: [&str; 5] = [LOW, MEDIUM, HIGH, XHIGH, MAX];
