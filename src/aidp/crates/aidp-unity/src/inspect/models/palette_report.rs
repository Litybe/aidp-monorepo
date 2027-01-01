use super::palette_color::PaletteColor;
use super::palette_source::PaletteSource;
use super::palette_summary::PaletteSummary;
use super::sprite_palette::SpritePalette;
use crate::inspect::kinds::PaletteMode;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PaletteReport {
    pub palette_sources: Vec<PaletteSource>,
    pub mode: PaletteMode,
    pub active_palette: Vec<String>,
    pub dominant_colors: Vec<PaletteColor>,
    pub summary: PaletteSummary,
    pub sprites: Vec<SpritePalette>,
}
