//! What one `.meta` or Unity YAML file declares.

use super::units::{parse_yaml, GUID_QUOTE_RE};
use super::{extension, AudioMeta, TextureMeta, YAML_HEADER};
use crate::models::constants::diff::META_SUFFIX;
use serde_yaml::Value;
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

/// Scenes and prefabs: where a missing script matters.
const SCRIPT_HOLDER_EXTS: [&str; 2] = ["prefab", "unity"];
const MISSING_SCRIPT: &str = "m_Script: {fileID: 0}";

/// What one asset `.meta` declares.
pub(super) struct Meta {
    pub(super) guid: String,
    pub(super) texture: Option<TextureMeta>,
    pub(super) audio: Option<AudioMeta>,
}

/// The GUIDs one Unity YAML file points to.
pub(super) struct TextRefs {
    pub(super) guids: Vec<String>,
    pub(super) missing_script: bool,
}

fn int(map: &Value, key: &str) -> Option<i64> {
    let sections = [None, Some("defaultSettings"), Some("textureSettings")];
    sections.iter().find_map(|section| {
        let holder = match section {
            Some(name) => map.get(name)?,
            None => map,
        };
        let value = holder.get(key)?;
        value.as_i64().or_else(|| value.as_bool().map(i64::from))
    })
}

fn texture_meta(importer: &Value) -> TextureMeta {
    let secondary = importer
        .get("secondarySpriteTextures")
        .and_then(Value::as_sequence)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let guid = item.get("texture")?.get("guid")?.as_str()?.to_string();
                    let name = item.get("name").and_then(Value::as_str).unwrap_or("");
                    Some((name.to_string(), guid))
                })
                .collect()
        })
        .unwrap_or_default();
    TextureMeta {
        texture_type: int(importer, "textureType"),
        ppu: importer.get("spritePixelsToUnits").and_then(Value::as_f64),
        filter_mode: int(importer, "filterMode"),
        compression: int(importer, "textureCompression"),
        secondary,
    }
}

fn audio_meta(importer: &Value) -> AudioMeta {
    AudioMeta {
        load_type: int(importer, "loadType"),
        force_to_mono: int(importer, "forceToMono").map(|v| v != 0),
        compression_format: int(importer, "compressionFormat"),
    }
}

pub(super) fn is_meta(path: &Path) -> bool {
    path.to_string_lossy().ends_with(META_SUFFIX)
}

fn guid_in(text: &str) -> Option<String> {
    GUID_QUOTE_RE.captures(text).map(|c| c[1].to_string())
}

pub(super) fn read_guid(path: &Path) -> Option<String> {
    guid_in(&std::fs::read_to_string(path).ok()?)
}

pub(super) fn read_meta(path: &Path) -> Option<Arc<Meta>> {
    let text = std::fs::read_to_string(path).ok()?;
    let guid = guid_in(&text)?;
    let doc = parse_yaml(&text);
    Some(Arc::new(Meta {
        guid,
        texture: doc.get("TextureImporter").map(texture_meta),
        audio: doc.get("AudioImporter").map(audio_meta),
    }))
}

pub(super) fn read_text_refs(file: &Path) -> Option<Arc<TextRefs>> {
    let bytes = std::fs::read(file).ok()?;
    if !bytes.starts_with(YAML_HEADER) {
        return None;
    }
    let text = String::from_utf8_lossy(&bytes);
    let ext = extension(&file.to_string_lossy());
    let guids: BTreeSet<&str> = GUID_QUOTE_RE
        .captures_iter(&text)
        .filter_map(|c| c.get(1).map(|m| m.as_str()))
        .collect();
    Some(Arc::new(TextRefs {
        guids: guids.into_iter().map(str::to_string).collect(),
        missing_script: SCRIPT_HOLDER_EXTS.contains(&ext.as_str()) && text.contains(MISSING_SCRIPT),
    }))
}
