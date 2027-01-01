//! P9: palette and pixel-art guard: partial alpha leaks and off-palette pixels in albedo PNG sprites.

use super::kinds::PaletteMode;
use super::sprites::is_normal_map;
use super::{extension, skipped, ProjectIndex};
use crate::assets::{unlinked_path, ASSETS_DIR};
use crate::UnityError;
use aidp_util::paths::to_forward_slashes;
use png::{ColorType, Decoder, Transformations};
use rayon::prelude::*;
use serde::Serialize;
use std::collections::HashMap;
use std::fs::File;
use std::io::BufReader;
use std::path::{Component, Path};
use walkdir::WalkDir;

const PNG_EXT: &str = "png";
const PALETTE_EXTS: [&str; 3] = ["gpl", "hex", "pal"];
const MAX_PNG_BYTES: u64 = 4 * 1024 * 1024;
const MAX_PIXELS: u64 = 16 * 1024 * 1024;
const MAX_PALETTE_BYTES: u64 = 1024 * 1024;
const DEFAULT_MAX_SPRITES: usize = 200;
const TOP_DOMINANT: usize = 32;
const TOP_EXTRACTED: usize = 16;
const TOP_SAMPLES: usize = 8;
const TEXTURE_TYPE_NORMAL_MAP: i64 = 1;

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

/// A palette file found in the project.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PaletteSource {
    pub path: String,
    pub name: String,
    pub color_count: usize,
}

/// An opaque color of the project.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PaletteColor {
    pub hex: String,
    pub pixel_count: u64,
    pub sprite_count: usize,
}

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

fn parse_hex(text: &str) -> Option<[u8; 3]> {
    let digits = text.trim().trim_start_matches('#');
    if !digits.is_ascii() {
        return None;
    }
    let byte = |s: &str| u8::from_str_radix(s, 16).ok();
    match digits.len() {
        3 => {
            let nibble = |i: usize| byte(&digits[i..=i]).map(|v| v * 17);
            Some([nibble(0)?, nibble(1)?, nibble(2)?])
        }
        6 | 8 => Some([
            byte(&digits[0..2])?,
            byte(&digits[2..4])?,
            byte(&digits[4..6])?,
        ]),
        _ => None,
    }
}

fn hex_of(rgb: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
}

/// Colors of a comma, space or line separated list (`#rrggbb` or `#rgb`), normalized to `#rrggbb`.
pub fn parse_palette_colors(text: &str) -> Result<Vec<String>, UnityError> {
    let mut colors: Vec<String> = Vec::new();
    for token in text
        .split(|c: char| c == ',' || c == ';' || c.is_whitespace())
        .filter(|t| !t.is_empty())
    {
        let rgb = parse_hex(token).ok_or_else(|| UnityError::InvalidValue {
            name: "palette",
            value: token.to_string(),
        })?;
        let hex = hex_of(rgb);
        if !colors.contains(&hex) {
            colors.push(hex);
        }
    }
    Ok(colors)
}

fn rgb_triplet(line: &str) -> Option<[u8; 3]> {
    let mut numbers = line.split_whitespace().map(|n| n.parse::<u8>().ok());
    Some([numbers.next()??, numbers.next()??, numbers.next()??])
}

fn parse_palette_file(ext: &str, text: &str) -> Vec<String> {
    let mut colors: Vec<String> = Vec::new();
    let mut push = |rgb: Option<[u8; 3]>| {
        if let Some(rgb) = rgb {
            let hex = hex_of(rgb);
            if !colors.contains(&hex) {
                colors.push(hex);
            }
        }
    };
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        match ext {
            "hex" => push(parse_hex(line.split_whitespace().next().unwrap_or(""))),
            _ => push(rgb_triplet(line)),
        }
    }
    colors
}

fn read_palette_file(path: &Path) -> Option<Vec<String>> {
    if std::fs::metadata(path).ok()?.len() > MAX_PALETTE_BYTES {
        return None;
    }
    let text = aidp_util::text::read_text_file(path).ok()?;
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    Some(parse_palette_file(&ext, &text))
}

fn is_palette_file(name: &str) -> bool {
    PALETTE_EXTS.contains(&extension(name).as_str())
}

fn discover_sources(root: &Path) -> Vec<PaletteSource> {
    let mut files: Vec<std::path::PathBuf> = Vec::new();
    if let Ok(entries) = std::fs::read_dir(root) {
        files.extend(entries.filter_map(Result::ok).map(|e| e.path()));
    }
    files.extend(
        WalkDir::new(root.join(ASSETS_DIR))
            .follow_links(false)
            .into_iter()
            .filter_entry(|e| !skipped(&e.file_name().to_string_lossy()))
            .filter_map(Result::ok)
            .map(|e| e.into_path()),
    );
    let mut sources: Vec<PaletteSource> = files
        .into_iter()
        .filter(|p| {
            is_palette_file(&p.to_string_lossy())
                && std::fs::symlink_metadata(p).is_ok_and(|meta| meta.is_file())
        })
        .filter_map(|p| {
            let colors = read_palette_file(&p)?;
            let path = to_forward_slashes(&p.strip_prefix(root).unwrap_or(&p).to_string_lossy());
            let name = p.file_stem()?.to_string_lossy().into_owned();
            Some(PaletteSource {
                path,
                name,
                color_count: colors.len(),
            })
        })
        .collect();
    sources.sort_by(|a, b| a.path.cmp(&b.path));
    sources
}

fn invalid(value: &str) -> UnityError {
    UnityError::InvalidValue {
        name: "palette_file",
        value: value.to_string(),
    }
}

fn load_palette_file(root: &Path, rel: &str) -> Result<Vec<String>, UnityError> {
    let relative = Path::new(rel);
    if rel.is_empty()
        || !relative
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
        || !is_palette_file(rel)
    {
        return Err(invalid(rel));
    }
    let colors = unlinked_path(root, relative)
        .and_then(|file| read_palette_file(&file))
        .ok_or_else(|| invalid(rel))?;
    if colors.is_empty() {
        return Err(invalid(&format!("{rel} holds no color")));
    }
    Ok(colors)
}

struct Decoded {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

fn decode_png(path: &Path) -> Option<Decoded> {
    let mut decoder = Decoder::new(BufReader::new(File::open(path).ok()?));
    decoder.set_transformations(
        Transformations::EXPAND | Transformations::STRIP_16 | Transformations::ALPHA,
    );
    let mut reader = decoder.read_info().ok()?;
    let (width, height) = (reader.info().width, reader.info().height);
    if u64::from(width) * u64::from(height) > MAX_PIXELS {
        return None;
    }
    let mut buffer = vec![0; reader.output_buffer_size()];
    let frame = reader.next_frame(&mut buffer).ok()?;
    let data = &buffer[..frame.buffer_size()];
    let rgba: Vec<u8> = match frame.color_type {
        ColorType::Rgba => data.to_vec(),
        ColorType::Rgb => data
            .chunks_exact(3)
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        ColorType::GrayscaleAlpha => data
            .chunks_exact(2)
            .flat_map(|p| [p[0], p[0], p[0], p[1]])
            .collect(),
        ColorType::Grayscale => data.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        ColorType::Indexed => return None,
    };
    Some(Decoded {
        width,
        height,
        rgba,
    })
}

fn pack(rgb: [u8; 3]) -> u32 {
    u32::from(rgb[0]) << 16 | u32::from(rgb[1]) << 8 | u32::from(rgb[2])
}

fn unpack(key: u32) -> [u8; 3] {
    [(key >> 16) as u8, (key >> 8) as u8, key as u8]
}

fn distance_sq(a: [u8; 3], b: [u8; 3]) -> u32 {
    (0..3)
        .map(|i| {
            let d = i32::from(a[i]) - i32::from(b[i]);
            (d * d) as u32
        })
        .sum()
}

fn is_albedo_png(asset: &super::Asset) -> bool {
    !asset.is_dir
        && asset.extension() == PNG_EXT
        && !is_normal_map(asset)
        && asset.texture.as_ref().and_then(|t| t.texture_type) != Some(TEXTURE_TYPE_NORMAL_MAP)
}

struct Scan {
    sprite: SpritePalette,
    colors: HashMap<u32, u64>,
}

/// The colors of one sprite; `guard` holds the canonical colors and the squared tolerance.
fn scan_sprite(
    root: &Path,
    asset: &super::Asset,
    guard: Option<(&Vec<[u8; 3]>, u32)>,
) -> Option<Scan> {
    if asset.size > MAX_PNG_BYTES {
        return None;
    }
    let image = decode_png(&root.join(&asset.path))?;
    let mut colors: HashMap<u32, u64> = HashMap::new();
    let mut partial = 0u64;
    for pixel in image.rgba.chunks_exact(4) {
        match pixel[3] {
            0 => {}
            255 => {
                *colors
                    .entry(pack([pixel[0], pixel[1], pixel[2]]))
                    .or_default() += 1
            }
            _ => partial += 1,
        }
    }
    let mut off: Vec<(u32, u64)> = Vec::new();
    if let Some((canon_rgb, limit_sq)) = guard {
        off = colors
            .iter()
            .filter(|(&key, _)| {
                let rgb = unpack(key);
                !canon_rgb.iter().any(|&c| distance_sq(c, rgb) <= limit_sq)
            })
            .map(|(&k, &n)| (k, n))
            .collect();
        off.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    }
    let sprite = SpritePalette {
        path: asset.path.clone(),
        guid: asset.guid.clone(),
        width: image.width,
        height: image.height,
        unique_colors: colors.len(),
        opaque_pixels: colors.values().sum(),
        partial_alpha_pixels: partial,
        off_palette_pixels: off.iter().map(|(_, n)| n).sum(),
        off_palette_samples: off
            .iter()
            .take(TOP_SAMPLES)
            .map(|&(k, _)| hex_of(unpack(k)))
            .collect(),
    };
    Some(Scan { sprite, colors })
}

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
