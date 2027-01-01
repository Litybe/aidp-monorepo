use super::ldtk_map::LdtkMap;
use super::scene_summary::SceneSummary;
use super::tag_manager::TagManager;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ScenesReport {
    pub tag_manager: TagManager,
    pub scenes: Vec<SceneSummary>,
    pub ldtk_maps: Vec<LdtkMap>,
}
