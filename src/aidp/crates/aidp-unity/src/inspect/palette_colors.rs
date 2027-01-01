//! Colors as text, and the palette files of the project.

use super::models::palette_source::PaletteSource;
use super::{extension, skipped};
use crate::assets::{unlinked_path, ASSETS_DIR};
use crate::error::UnityError;
use aidp_util::paths::to_forward_slashes;
use std::path::{Component, Path};
use walkdir::WalkDir;

const PALETTE_EXTS: [&str; 3] = ["gpl", "hex", "pal"];
const MAX_PALETTE_BYTES: u64 = 1024 * 1024;

pub(super) fn parse_hex(text: &str) -> Option<[u8; 3]> {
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

pub(super) fn hex_of(rgb: [u8; 3]) -> String {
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

pub(super) fn discover_sources(root: &Path) -> Vec<PaletteSource> {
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

pub(super) fn load_palette_file(root: &Path, rel: &str) -> Result<Vec<String>, UnityError> {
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
