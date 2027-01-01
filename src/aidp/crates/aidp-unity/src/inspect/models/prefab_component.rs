use super::prefab_field::PrefabField;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PrefabComponent {
    pub file_id: String,
    pub class_id: u32,
    pub type_name: String,
    pub script_path: Option<String>,
    pub missing_script: bool,
    pub fields: Vec<PrefabField>,
}
