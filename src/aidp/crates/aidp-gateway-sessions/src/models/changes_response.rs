use crate::changes::ChangedFile;
use serde::Serialize;
use serde_json::Value;

/// The body of `GET /api/sessions/:id/changes`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangesResponse<'a> {
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub base_sha_missing: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    pub cwd: String,
    pub deletions: u32,
    pub files: Vec<ChangedFile>,
    pub insertions: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pr: Option<Value>,
    pub session_id: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_sha: Option<&'a str>,
}

#[cfg(test)]
#[path = "../../tests/unit/changes_response_tests.rs"]
mod tests;
