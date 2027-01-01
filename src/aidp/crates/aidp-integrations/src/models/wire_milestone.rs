//! The milestone of an issue; `gh issue list` and REST spell the date apart.

use serde::Deserialize;

/// The milestone of an issue; `gh issue list` and REST spell the date apart.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct WireMilestone {
    #[serde(deserialize_with = "crate::lenient::value")]
    pub title: Option<String>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub number: Option<u64>,
    #[serde(rename = "dueOn", deserialize_with = "crate::lenient::value")]
    pub due_on_cli: Option<String>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub due_on: Option<String>,
}
