use serde::Deserialize;

/// One limit window of `hermes usage --json`.
#[derive(Debug, Default, Deserialize)]
pub struct HermesUsageWindow {
    #[serde(default, deserialize_with = "crate::lenient::field")]
    pub label: Option<String>,
    #[serde(default, deserialize_with = "crate::lenient::field")]
    pub used_percent: Option<f64>,
    #[serde(default, deserialize_with = "crate::lenient::field")]
    pub resets_at: Option<String>,
}
