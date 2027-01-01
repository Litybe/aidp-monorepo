use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ScriptableRow {
    pub path: String,
    pub guid: String,
    pub name: String,
    pub file_id: String,
    pub fields: BTreeMap<String, String>,
    pub anomalies: Vec<String>,
}
