use crate::lenient_body::lenient;
use serde::Deserialize;
use std::collections::BTreeMap;

/// What a client sends to create or update a preset; a non-empty `id` means update.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PresetInput {
    #[serde(deserialize_with = "lenient")]
    pub id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    pub name: Option<String>,
    #[serde(deserialize_with = "lenient")]
    pub project_id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    pub template_id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    pub target: Option<String>,
    #[serde(deserialize_with = "lenient")]
    pub inputs: Option<BTreeMap<String, String>>,
    #[serde(deserialize_with = "lenient")]
    pub permission_mode: Option<String>,
    #[serde(deserialize_with = "lenient")]
    pub model: Option<String>,
    #[serde(deserialize_with = "lenient")]
    pub effort: Option<String>,
    #[serde(deserialize_with = "lenient")]
    pub engine: Option<String>,
    #[serde(deserialize_with = "lenient")]
    pub autonomous: bool,
}
