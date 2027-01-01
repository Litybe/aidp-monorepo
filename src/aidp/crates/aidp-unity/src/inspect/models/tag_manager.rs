use super::sorting_layer::SortingLayer;
use serde::Serialize;

#[derive(Debug, Clone, Default, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct TagManager {
    pub tags: Vec<String>,
    pub layers: Vec<String>,
    pub sorting_layers: Vec<SortingLayer>,
    pub rendering_layers: Vec<String>,
}
