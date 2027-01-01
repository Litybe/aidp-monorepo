use super::scriptable_column::ScriptableColumn;
use super::scriptable_row::ScriptableRow;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ScriptableTable {
    pub script_guid: String,
    pub script_name: String,
    pub script_path: Option<String>,
    pub columns: Vec<ScriptableColumn>,
    pub rows: Vec<ScriptableRow>,
}
