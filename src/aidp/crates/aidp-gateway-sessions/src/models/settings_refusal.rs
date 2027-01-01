use crate::models::settings_issue::SettingsIssue;
use serde::Serialize;

/// The body of a refused settings change.
#[derive(Serialize)]
pub struct SettingsRefusal {
    pub code: &'static str,
    pub error: &'static str,
    pub issues: Vec<SettingsIssue>,
}

#[cfg(test)]
#[path = "../../tests/unit/settings_refusal_tests.rs"]
mod tests;
