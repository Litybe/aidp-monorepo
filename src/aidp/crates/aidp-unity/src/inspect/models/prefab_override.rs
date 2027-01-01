use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PrefabOverride {
    pub prefab_instance_id: String,
    pub target_file_id: String,
    pub property_path: String,
    pub value: String,
    pub object_reference: Option<String>,
}
