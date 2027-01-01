//! An issue from `gh issue list --json` or the REST API.

use crate::models::enums::wire_label::WireLabel;
use crate::models::wire_milestone::WireMilestone;
use serde::Deserialize;

/// An issue from `gh issue list --json` or the REST API.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct WireIssue {
    #[serde(deserialize_with = "crate::lenient::value")]
    pub number: Option<u64>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub title: Option<String>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub body: Option<String>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub labels: Vec<WireLabel>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub milestone: Option<WireMilestone>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub state: Option<String>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub url: Option<String>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub html_url: Option<String>,
    #[serde(rename = "createdAt", deserialize_with = "crate::lenient::value")]
    pub created_at_cli: Option<String>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub created_at: Option<String>,
    #[serde(rename = "updatedAt", deserialize_with = "crate::lenient::value")]
    pub updated_at_cli: Option<String>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub updated_at: Option<String>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub repository_url: Option<String>,
}
