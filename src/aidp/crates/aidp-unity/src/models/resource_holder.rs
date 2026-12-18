use serde::Serialize;

/// Who holds a resource.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceHolder {
    pub flow_key: String,
    pub ticket_key: String,
    pub step_id: String,
    pub since: String,
}
