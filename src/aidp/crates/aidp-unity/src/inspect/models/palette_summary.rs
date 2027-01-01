use serde::Serialize;

#[derive(Debug, Clone, Default, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PaletteSummary {
    pub sprites_scanned: usize,
    pub sprites_skipped: usize,
    pub sprites_with_partial_alpha: usize,
    pub total_partial_alpha_pixels: u64,
    pub sprites_with_off_palette: usize,
    pub total_off_palette_pixels: u64,
    pub total_unique_colors: usize,
}
