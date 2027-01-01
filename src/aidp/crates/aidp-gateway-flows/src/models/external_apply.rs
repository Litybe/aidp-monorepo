use crate::models::enums::ExternalOutcome;
use serde_json::Value;
use std::collections::BTreeMap;

/// A caller's result being applied to a pending job of run `key`.
pub(crate) struct ExternalApply<'a> {
    pub key: &'a str,
    pub outcome: ExternalOutcome,
    pub outputs: BTreeMap<String, Value>,
    pub at: &'a str,
}
