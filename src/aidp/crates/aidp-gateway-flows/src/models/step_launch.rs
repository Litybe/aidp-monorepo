use serde_json::Value;
use std::collections::BTreeMap;

/// The `start_pipeline` effect of one step.
pub(crate) struct StepLaunch<'a> {
    pub effect: &'a str,
    pub step: &'a str,
    pub template: &'a str,
    pub with: &'a BTreeMap<String, Value>,
    /// Reasoning effort of a retry.
    pub effort: Option<&'a str>,
}
