use crate::models::enums::checkout_reason::CheckoutReason;
use serde::Serialize;

/// What `git-restore` prints; field order is the printed key order.
#[derive(Serialize, Default)]
pub struct RestoreOutcome<'a> {
    pub base: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub branch: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commented: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub files: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pulled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<CheckoutReason>,
    pub restored: bool,
}
