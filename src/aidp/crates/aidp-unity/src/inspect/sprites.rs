//! P2: sprites and textures with their import settings and normal map link.

use super::{ProjectIndex, TextureMeta};
use crate::UnityError;
use serde::Serialize;
use std::path::Path;

const TEXTURE_EXTS: [&str; 5] = ["png", "jpg", "jpeg", "tga", "webp"];
const TEXTURE_TYPE_NORMAL_MAP: i64 = 1;
const TEXTURE_TYPE_SPRITE: i64 = 8;
const FILTER_POINT: i64 = 0;
const COMPRESSION_NONE: i64 = 0;
const NORMAL_SUFFIXES: [&str; 3] = ["_n", "_normal", "_Normal"];

#[derive(Debug, Clone, Serialize)]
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
    let index = ProjectIndex::build(project_root)?;
    Ok(index
        .assets
        .iter()
        .enumerate()
        .filter(|(_, a)| !a.is_dir && TEXTURE_EXTS.contains(&a.extension().as_str()))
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
        .collect())
}
