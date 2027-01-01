use serde::Serialize;

/// An opaque color of the project.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PaletteColor {
    pub hex: String,
    pub pixel_count: u64,
    pub sprite_count: usize,
}
