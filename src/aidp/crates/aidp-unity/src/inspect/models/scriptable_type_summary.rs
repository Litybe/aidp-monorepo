use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ScriptableTypeSummary {
    pub script_guid: String,
    pub script_name: String,
    pub script_path: Option<String>,
    pub count: usize,
    pub folders: Vec<String>,
    pub anomaly_count: usize,
}
