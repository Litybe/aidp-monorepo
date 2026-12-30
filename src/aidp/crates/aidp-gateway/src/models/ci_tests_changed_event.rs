use serde::Serialize;

/// Payload of the bus event of a CI test run that wrote progress; `key` is the branch's ticket.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CiTestsChangedEvent {
    pub key: Option<String>,
    pub run_id: String,
    pub branch: String,
}
