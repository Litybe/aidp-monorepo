use serde::Serialize;

/// Bus payload of `automation.saved`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutomationSavedEvent<'a> {
    pub automation_id: &'a str,
    pub name: &'a str,
    pub enabled: bool,
}
