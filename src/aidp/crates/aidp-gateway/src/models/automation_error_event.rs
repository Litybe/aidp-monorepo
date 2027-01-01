use serde::Serialize;

/// Bus payload of `automation.error`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutomationErrorEvent<'a> {
    pub automation_id: &'a str,
    pub name: &'a str,
    pub error: String,
}
