//! P9: palette and pixel-art guard: partial alpha leaks and off-palette pixels in albedo PNG sprites.

use super::kinds::PaletteMode;
use super::models::palette_color::PaletteColor;
use super::models::palette_options::{PaletteOptions, DEFAULT_MAX_SPRITES};
use super::models::palette_report::PaletteReport;
use super::models::palette_summary::PaletteSummary;
use super::models::sprite_palette::SpritePalette;
use super::palette_colors::{
    discover_sources, hex_of, load_palette_file, parse_hex, parse_palette_colors,
};
use super::palette_scan::{is_albedo_png, scan_sprite, unpack, Scan};
use super::ProjectIndex;
use crate::error::UnityError;
use rayon::prelude::*;
use std::collections::HashMap;
use std::path::Path;

const TOP_DOMINANT: usize = 32;
const TOP_EXTRACTED: usize = 16;

pub fn inspect_palette(
    project_root: &Path,
    options: &PaletteOptions,
) -> Result<PaletteReport, UnityError> {
    inspect_palette_with_index(project_root, &ProjectIndex::build(project_root)?, options)
}

pub fn inspect_palette_with_index(
    root: &Path,
    index: &ProjectIndex,
    options: &PaletteOptions,
) -> Result<PaletteReport, UnityError> {
    let (mode, canon): (PaletteMode, Vec<String>) =
        match (&options.custom_palette, &options.palette_file) {
            (Some(colors), _) if !colors.is_empty() => (
                PaletteMode::Custom,
                parse_palette_colors(&colors.join(","))?,
            ),
            (_, Some(file)) if !file.is_empty() => {
                (PaletteMode::File, load_palette_file(root, file)?)
            }
            _ => (PaletteMode::Extracted, Vec::new()),
        };
    let canon_rgb: Vec<[u8; 3]> = canon.iter().filter_map(|c| parse_hex(c)).collect();
    let limit_sq = u32::from(options.tolerance) * u32::from(options.tolerance);
    let guard = mode != PaletteMode::Extracted;
    let mut candidates: Vec<&super::Asset> =
        index.assets.iter().filter(|a| is_albedo_png(a)).collect();
    candidates.sort_by(|a, b| a.path.cmp(&b.path));
    let max = options.max_sprites.unwrap_or(DEFAULT_MAX_SPRITES);
    let mut summary = PaletteSummary::default();
    let mut project_colors: HashMap<u32, (u64, usize)> = HashMap::new();
    let mut sprites = Vec::new();
    let mut next = 0;
    while next < candidates.len() && sprites.len() < max {
        let end = candidates.len().min(next + (max - sprites.len()));
        let scans: Vec<Option<Scan>> = candidates[next..end]
            .par_iter()
            .map(|asset| scan_sprite(root, asset, guard.then_some((&canon_rgb, limit_sq))))
            .collect();
        next = end;
        for scan in scans {
            let Some(scan) = scan else {
                summary.sprites_skipped += 1;
                continue;
            };
            for (&key, &count) in &scan.colors {
                let entry = project_colors.entry(key).or_default();
                entry.0 += count;
                entry.1 += 1;
            }
            let sprite = scan.sprite;
            summary.sprites_scanned += 1;
            summary.total_partial_alpha_pixels += sprite.partial_alpha_pixels;
            summary.total_off_palette_pixels += sprite.off_palette_pixels;
            summary.sprites_with_partial_alpha += usize::from(sprite.partial_alpha_pixels > 0);
            summary.sprites_with_off_palette += usize::from(sprite.off_palette_pixels > 0);
            sprites.push(sprite);
        }
    }
    summary.sprites_skipped += candidates.len() - next;
    summary.total_unique_colors = project_colors.len();
    let mut dominant: Vec<PaletteColor> = project_colors
        .into_iter()
        .map(|(key, (pixel_count, sprite_count))| PaletteColor {
            hex: hex_of(unpack(key)),
            pixel_count,
            sprite_count,
        })
        .collect();
    dominant.sort_by(|a, b| {
        b.pixel_count
            .cmp(&a.pixel_count)
            .then_with(|| a.hex.cmp(&b.hex))
    });
    dominant.truncate(TOP_DOMINANT);
    let active_palette = if guard {
        canon
    } else {
        dominant
            .iter()
            .take(TOP_EXTRACTED)
            .map(|c| c.hex.clone())
            .collect()
    };
    sprites.sort_by(|a, b| {
        let issues = |s: &SpritePalette| s.partial_alpha_pixels + s.off_palette_pixels;
        issues(b).cmp(&issues(a)).then_with(|| a.path.cmp(&b.path))
    });
    Ok(PaletteReport {
        palette_sources: discover_sources(root),
        mode,
        active_palette,
        dominant_colors: dominant,
        summary,
        sprites,
    })
}
