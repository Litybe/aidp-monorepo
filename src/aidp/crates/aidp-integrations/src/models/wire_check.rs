//! A check run or a status context of a rollup.

use crate::models::wire_check_suite::WireCheckSuite;
use crate::pr::{CheckConclusion, CheckRunStatus, StatusContextState};
use serde::Deserialize;

/// A check run or a status context of a rollup.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WireCheck {
    #[serde(rename = "__typename", deserialize_with = "crate::lenient::value")]
    pub typename: Option<String>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub context: Option<String>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub name: Option<String>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub state: Option<StatusContextState>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub status: Option<CheckRunStatus>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub conclusion: Option<CheckConclusion>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub target_url: Option<String>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub details_url: Option<String>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub started_at: Option<String>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub check_suite: Option<WireCheckSuite>,
}
