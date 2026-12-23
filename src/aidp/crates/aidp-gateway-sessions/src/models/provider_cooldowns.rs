use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// The persisted cooldown ends, as unix milliseconds by provider id.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderCooldowns {
    #[serde(default)]
    pub until_ms: BTreeMap<String, i64>,
}
