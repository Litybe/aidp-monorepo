use serde::Serialize;

#[derive(Debug, Clone, Default, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SortingLayer {
    pub name: String,
    pub unique_id: String,
    pub locked: bool,
}
