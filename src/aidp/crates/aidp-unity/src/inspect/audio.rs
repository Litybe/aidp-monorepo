//! P5: audio clips with their import settings and references.

use super::{Asset, ProjectIndex};
use crate::UnityError;
use serde::Serialize;
use std::path::Path;

const AUDIO_EXTS: [&str; 4] = ["wav", "ogg", "mp3", "aiff"];
const LOAD_DECOMPRESS_ON_LOAD: i64 = 0;
const LARGE_CLIP_BYTES: u64 = 2 * 1024 * 1024;
const SFX_CLIP_BYTES: u64 = 300 * 1024;

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct AudioClip {
    pub path: String,
    pub guid: String,
    pub size_bytes: u64,
    pub extension: String,
    pub load_type: Option<i64>,
    pub force_to_mono: Option<bool>,
    pub compression_format: Option<i64>,
    pub referenced_by: Vec<String>,
    pub warnings: Vec<String>,
}

pub(super) fn audio_warnings(asset: &Asset) -> Vec<String> {
    let mut warnings = Vec::new();
    let Some(meta) = &asset.audio else {
        return warnings;
    };
    if asset.size > LARGE_CLIP_BYTES && meta.load_type == Some(LOAD_DECOMPRESS_ON_LOAD) {
        warnings.push(format!(
            "{} KB clip with loadType DecompressOnLoad: use Streaming or CompressedInMemory",
            asset.size / 1024
        ));
    }
    if asset.size < SFX_CLIP_BYTES && meta.force_to_mono == Some(false) {
        warnings.push("short SFX with forceToMono off".to_string());
    }
    warnings
}

pub fn inspect_audio(project_root: &Path) -> Result<Vec<AudioClip>, UnityError> {
    Ok(inspect_audio_with_index(&ProjectIndex::build(
        project_root,
    )?))
}

pub fn inspect_audio_with_index(index: &ProjectIndex) -> Vec<AudioClip> {
    index
        .assets
        .iter()
        .enumerate()
        .filter(|(_, a)| !a.is_dir && AUDIO_EXTS.contains(&a.extension().as_str()))
        .map(|(i, a)| {
            let meta = a.audio.clone().unwrap_or_default();
            AudioClip {
                path: a.path.clone(),
                guid: a.guid.clone(),
                size_bytes: a.size,
                extension: a.extension(),
                load_type: meta.load_type,
                force_to_mono: meta.force_to_mono,
                compression_format: meta.compression_format,
                referenced_by: index.referenced_by[i]
                    .iter()
                    .map(|&j| index.assets[j].path.clone())
                    .collect(),
                warnings: audio_warnings(a),
            }
        })
        .collect()
}
