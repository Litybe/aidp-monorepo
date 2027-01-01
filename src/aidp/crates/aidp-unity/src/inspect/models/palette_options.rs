use crate::error::UnityError;
use crate::inspect::palette_colors::parse_palette_colors;

pub(in crate::inspect) const DEFAULT_MAX_SPRITES: usize = 200;

/// Options of a palette scan.
#[derive(Debug, Clone)]
pub struct PaletteOptions {
    /// Canonical colors as `#rrggbb`.
    pub custom_palette: Option<Vec<String>>,
    /// Palette file path relative to the project (`.gpl`, `.hex`, `.pal`).
    pub palette_file: Option<String>,
    /// Euclidean RGB distance under which a color still counts as on-palette.
    pub tolerance: u8,
    /// Sprites decoded at most (200 when `None`).
    pub max_sprites: Option<usize>,
}

impl Default for PaletteOptions {
    fn default() -> Self {
        Self {
            custom_palette: None,
            palette_file: None,
            tolerance: 0,
            max_sprites: Some(DEFAULT_MAX_SPRITES),
        }
    }
}

impl PaletteOptions {
    /// The options from the text a caller typed; `colors` holding no color means no custom palette.
    pub fn from_text(
        colors: Option<&str>,
        palette_file: Option<String>,
    ) -> Result<Self, UnityError> {
        Ok(Self {
            custom_palette: colors
                .map(parse_palette_colors)
                .transpose()?
                .filter(|colors| !colors.is_empty()),
            palette_file,
            ..Self::default()
        })
    }
}
