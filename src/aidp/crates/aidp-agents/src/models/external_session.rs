use serde::Serialize;

/// A session transcript a provider stored outside the gateway, listed for one project.
#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ExternalSession {
    pub id: String,
    pub first_prompt: String,
    pub modified: String,
}
