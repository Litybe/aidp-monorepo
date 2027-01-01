use serde::Serialize;
use serde_json::Value;

/// Body of a prefab or ScriptableObject patch.
#[derive(Serialize)]
pub struct PatchBody<'a> {
    pub dry_run: bool,
    pub path: &'a str,
    pub patches: &'a Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project: Option<&'a str>,
}
