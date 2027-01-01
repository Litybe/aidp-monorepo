use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(rename = "LdtkLevel"))]
pub struct LdtkLevelSummary {
    pub identifier: String,
    pub uid: i64,
    pub world_x: i64,
    pub world_y: i64,
    pub px_wid: i64,
    pub px_hei: i64,
    pub bg_color: Option<String>,
    pub neighbours: Vec<i64>,
    pub entity_count: usize,
    pub light_entity_count: usize,
}
