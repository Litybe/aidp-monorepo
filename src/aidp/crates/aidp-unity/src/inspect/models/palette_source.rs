use serde::Serialize;

/// A palette file found in the project.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PaletteSource {
    pub path: String,
    pub name: String,
    pub color_count: usize,
}
