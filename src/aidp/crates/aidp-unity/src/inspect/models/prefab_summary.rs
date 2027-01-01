use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PrefabSummary {
    pub path: String,
    pub guid: String,
    pub root_name: String,
    pub is_variant: bool,
    pub source_prefab_path: Option<String>,
    pub game_object_count: usize,
    pub component_count: usize,
    pub missing_script_count: usize,
    pub size_bytes: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub error: Option<String>,
}
