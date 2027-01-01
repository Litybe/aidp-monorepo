use crate::models::constants::resource;
use crate::models::enums::{StepReason, StepStatus};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// Runtime state of one step.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct StepState {
    pub status: StepStatus,
    #[serde(default)]
    pub reason: Option<String>,
    #[serde(default)]
    pub detail: Option<String>,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "Record<string, unknown>"))]
    pub outputs: BTreeMap<String, Value>,
    #[serde(default)]
    pub iteration: u32,
    #[serde(default)]
    pub warnings: Vec<String>,
    #[serde(default)]
    pub started_at: Option<String>,
    #[serde(default)]
    pub finished_at: Option<String>,
    #[serde(default)]
    pub phase: Option<String>,
}

impl StepState {
    /// True when the stored reason is exactly this one.
    pub fn has_reason(&self, reason: StepReason) -> bool {
        self.reason.as_deref() == Some(reason.as_str())
    }

    /// True when the stored reason names a busy shared resource.
    pub fn waits_for_resource(&self) -> bool {
        self.reason
            .as_deref()
            .is_some_and(|reason| reason.starts_with(resource::REASON_PREFIX))
    }
}
