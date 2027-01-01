//! The colors of one PNG sprite, and how many of them leave the palette.

use super::models::sprite_palette::SpritePalette;
use super::palette_colors::hex_of;
use super::sprites::is_normal_map;
use super::texture_type::TextureType;
use super::Asset;
use png::{ColorType, Decoder, Transformations};
use std::collections::HashMap;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;

const PNG_EXT: &str = "png";
const MAX_PNG_BYTES: u64 = 4 * 1024 * 1024;
const MAX_PIXELS: u64 = 16 * 1024 * 1024;
const TOP_SAMPLES: usize = 8;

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

pub(super) fn unpack(key: u32) -> [u8; 3] {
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

pub(super) fn is_albedo_png(asset: &Asset) -> bool {
    !asset.is_dir
        && asset.extension() == PNG_EXT
        && !is_normal_map(asset)
        && !TextureType::NormalMap.is(asset.texture.as_ref().and_then(|t| t.texture_type))
}

pub(super) struct Scan {
    pub(super) sprite: SpritePalette,
    pub(super) colors: HashMap<u32, u64>,
}

/// The colors of one sprite; `guard` holds the canonical colors and the squared tolerance.
pub(super) fn scan_sprite(
    root: &Path,
    asset: &Asset,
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
