use serde::Serialize;

/// Body of a session started from a prompt.
#[derive(Serialize)]
pub struct SessionStartBody<'a> {
    pub engine: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<&'a str>,
    #[serde(rename = "projectId")]
    pub project_id: &'a str,
    pub prompt: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider: Option<&'a str>,
}
