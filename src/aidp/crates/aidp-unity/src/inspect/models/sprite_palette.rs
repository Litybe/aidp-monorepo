use serde::Serialize;

/// The palette state of one sprite.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SpritePalette {
    pub path: String,
    pub guid: String,
    pub width: u32,
    pub height: u32,
    pub unique_colors: usize,
    pub opaque_pixels: u64,
    pub partial_alpha_pixels: u64,
    pub off_palette_pixels: u64,
    pub off_palette_samples: Vec<String>,
}
