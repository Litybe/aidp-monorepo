use serde::Serialize;

/// Bus payload of `automation.run`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutomationRunEvent<'a> {
    pub automation_id: &'a str,
    pub name: &'a str,
    pub run_id: &'a str,
    pub status: &'a str,
    pub reason: &'a str,
    pub session_id: Option<&'a str>,
    pub note: Option<&'a str>,
}
