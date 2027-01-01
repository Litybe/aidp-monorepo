use serde::Serialize;

/// Bus payload of `automation.skipped`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutomationSkippedEvent<'a> {
    pub automation_id: &'a str,
    pub name: &'a str,
    pub trigger: &'a str,
    pub skipped: &'a str,
}
