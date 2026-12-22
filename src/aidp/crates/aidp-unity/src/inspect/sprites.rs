//! P2: sprites and textures with their import settings and normal map link.

use super::units::{id_of, parse_yaml, text_of, vec3};
use super::{ProjectIndex, TextureMeta};
use crate::UnityError;
use serde::Serialize;
use serde_yaml::Value;
use std::collections::HashMap;
use std::path::Path;

const TEXTURE_EXTS: [&str; 5] = ["png", "jpg", "jpeg", "tga", "webp"];
const TEXTURE_TYPE_NORMAL_MAP: i64 = 1;
const TEXTURE_TYPE_SPRITE: i64 = 8;
const FILTER_POINT: i64 = 0;
const COMPRESSION_NONE: i64 = 0;
const NORMAL_SUFFIXES: [&str; 3] = ["_n", "_normal", "_nrm"];

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SpriteInfo {
    pub path: String,
    pub guid: String,
    pub size_bytes: u64,
    pub texture_type: Option<i64>,
    pub ppu: Option<f64>,
    pub filter_mode: Option<i64>,
    pub compression: Option<i64>,
    pub normal_map_path: Option<String>,
    pub normal_map_linked_in_meta: bool,
    /// `None` without a normal map; else whether its import type is NormalMap.
    pub normal_map_type_ok: Option<bool>,
    pub referenced_by_count: usize,
}

/// Why a pixel-art sprite import is wrong, if it is.
pub(super) fn pixel_art_warning(meta: &TextureMeta) -> Option<String> {
    if meta.texture_type != Some(TEXTURE_TYPE_SPRITE) {
        return None;
    }
    let mut problems = Vec::new();
    if meta.filter_mode.is_some_and(|v| v != FILTER_POINT) {
        problems.push("filterMode is not Point");
    }
    if meta.compression.is_some_and(|v| v != COMPRESSION_NONE) {
        problems.push("textureCompression is not None");
    }
    (!problems.is_empty()).then(|| problems.join(", "))
}

pub fn inspect_sprites(project_root: &Path) -> Result<Vec<SpriteInfo>, UnityError> {
    Ok(inspect_sprites_with_index(&ProjectIndex::build(
        project_root,
    )?))
}

pub(super) fn is_normal_map(asset: &super::Asset) -> bool {
    if asset.texture.as_ref().and_then(|t| t.texture_type) == Some(TEXTURE_TYPE_NORMAL_MAP) {
        return true;
    }
    let stem = asset
        .path
        .rsplit_once('.')
        .map_or(asset.path.as_str(), |s| s.0);
    let stem = stem.to_ascii_lowercase();
    NORMAL_SUFFIXES.iter().any(|s| stem.ends_with(s))
}

pub fn inspect_sprites_with_index(index: &ProjectIndex) -> Vec<SpriteInfo> {
    index
        .assets
        .iter()
        .enumerate()
        .filter(|(_, a)| {
            !a.is_dir && TEXTURE_EXTS.contains(&a.extension().as_str()) && !is_normal_map(a)
        })
        .map(|(i, a)| {
            let meta = a.texture.clone().unwrap_or_default();
            let linked = meta
                .secondary
                .iter()
                .filter_map(|(_, guid)| index.find_guid(guid))
                .next();
            let by_convention = || {
                let (stem, ext) = a.path.rsplit_once('.')?;
                NORMAL_SUFFIXES
                    .iter()
                    .find_map(|suffix| index.find_path(&format!("{stem}{suffix}.{ext}")))
            };
            let normal = linked.or_else(by_convention);
            SpriteInfo {
                path: a.path.clone(),
                guid: a.guid.clone(),
                size_bytes: a.size,
                texture_type: meta.texture_type,
                ppu: meta.ppu,
                filter_mode: meta.filter_mode,
                compression: meta.compression,
                normal_map_path: normal.map(|n| index.assets[n].path.clone()),
                normal_map_linked_in_meta: linked.is_some(),
                normal_map_type_ok: normal.map(|n| {
                    index.assets[n]
                        .texture
                        .as_ref()
                        .and_then(|t| t.texture_type)
                        == Some(TEXTURE_TYPE_NORMAL_MAP)
                }),
                referenced_by_count: index.referenced_by[i].len(),
            }
        })
        .collect()
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(rename = "SliceRect"))]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// One slice of a spritesheet `.png.meta`.
#[derive(Debug, Clone, Serialize)]
pub struct SpriteSlice {
    pub name: String,
    pub internal_id: String,
    pub rect: Rect,
    pub pivot: [f32; 2],
}

/// Slices and import scale of a texture `.png.meta`.
#[derive(Debug, Clone, Serialize)]
pub struct SpriteSheet {
    pub path: String,
    pub guid: String,
    pub pixels_per_unit: f64,
    pub single_pivot: [f32; 2],
    pub slices: Vec<SpriteSlice>,
    #[serde(skip)]
    recycle: HashMap<String, String>,
}

/// A sprite reference `(guid, fileID)` resolved against its texture.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SpriteRef {
    pub guid: String,
    pub file_id: String,
    pub texture_path: String,
    pub sprite_name: Option<String>,
    pub rect: Option<Rect>,
    pub pivot: [f32; 2],
    pub pixels_per_unit: f64,
}

const DEFAULT_PPU: f64 = 100.0;
const CENTER: [f32; 2] = [0.5, 0.5];

fn pair(value: Option<&Value>) -> [f32; 2] {
    let v = vec3(value, [CENTER[0], CENTER[1], 0.0]);
    [v[0], v[1]]
}

/// The slices of the texture `rel` (`Assets/...png`), empty for a single sprite.
pub fn read_sprite_sheet(root: &Path, index: &ProjectIndex, rel: &str) -> Option<SpriteSheet> {
    let asset = &index.assets[index.find_path(rel)?];
    let text = std::fs::read_to_string(root.join(format!("{rel}.meta"))).ok()?;
    let doc = parse_yaml(&text);
    let importer = doc.get("TextureImporter")?;
    let slices = importer
        .get("spriteSheet")
        .and_then(|s| s.get("sprites"))
        .and_then(Value::as_sequence)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let rect = item.get("rect")?;
                    let n = |k: &str| rect.get(k).and_then(Value::as_f64).map(|v| v as f32);
                    Some(SpriteSlice {
                        name: item.get("name").map(text_of).unwrap_or_default(),
                        internal_id: item.get("internalID").and_then(id_of).unwrap_or_default(),
                        rect: Rect {
                            x: n("x")?,
                            y: n("y")?,
                            width: n("width")?,
                            height: n("height")?,
                        },
                        pivot: pair(item.get("pivot")),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let recycle = importer
        .get("fileIDToRecycleName")
        .and_then(Value::as_mapping)
        .map(|map| {
            map.iter()
                .filter_map(|(k, v)| Some((id_of(k)?, text_of(v))))
                .collect()
        })
        .unwrap_or_default();
    Some(SpriteSheet {
        path: asset.path.clone(),
        guid: asset.guid.clone(),
        pixels_per_unit: importer
            .get("spritePixelsToUnits")
            .and_then(Value::as_f64)
            .unwrap_or(DEFAULT_PPU),
        single_pivot: pair(importer.get("spritePivot")),
        slices,
        recycle,
    })
}

/// Resolves sprite references, reading each `.png.meta` once.
#[derive(Default)]
pub struct SpriteResolver {
    sheets: HashMap<String, Option<SpriteSheet>>,
}

impl SpriteResolver {
    pub fn resolve(
        &mut self,
        root: &Path,
        index: &ProjectIndex,
        guid: &str,
        file_id: &str,
    ) -> Option<SpriteRef> {
        let asset = index.find_guid(guid)?;
        let path = index.assets[asset].path.clone();
        let sheet = self
            .sheets
            .entry(guid.to_string())
            .or_insert_with(|| read_sprite_sheet(root, index, &path))
            .as_ref()?;
        let by_id = sheet.slices.iter().find(|s| s.internal_id == file_id);
        let by_name = sheet
            .recycle
            .get(file_id)
            .and_then(|name| sheet.slices.iter().find(|s| &s.name == name));
        let slice = by_id.or(by_name);
        Some(SpriteRef {
            guid: guid.to_string(),
            file_id: file_id.to_string(),
            texture_path: path,
            sprite_name: slice
                .map(|s| s.name.clone())
                .or_else(|| sheet.recycle.get(file_id).cloned()),
            rect: slice.map(|s| s.rect.clone()),
            pivot: slice.map_or(sheet.single_pivot, |s| s.pivot),
            pixels_per_unit: sheet.pixels_per_unit,
        })
    }
}
