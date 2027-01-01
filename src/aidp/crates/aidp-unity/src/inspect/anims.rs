use super::sprites::{Rect, SpriteResolver};
use super::units::{
    flag, id_of, invalid, parse_yaml, read_yaml_asset, split_docs, text_of, CLASS_ANIMATION_CLIP,
};
use super::ProjectIndex;
use crate::error::UnityError;
use rayon::prelude::*;
use serde::Serialize;
use serde_yaml::Value;
use std::path::Path;

const ANIM_EXT: &str = ".anim";
const SPRITE_ATTRIBUTE: &str = "m_Sprite";
const COLLIDER_ATTRIBUTES: [&str; 4] = ["m_Offset", "m_Size", "m_Enabled", "m_IsActive"];

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct AnimSummary {
    pub path: String,
    pub guid: String,
    pub name: String,
    pub sample_rate: f64,
    pub duration_sec: f64,
    pub frame_count: usize,
    pub loop_time: bool,
    pub event_count: usize,
    pub collider_curve_count: usize,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct AnimFrame {
    pub time: f64,
    pub frame_index: usize,
    pub guid: String,
    pub file_id: String,
    pub texture_path: Option<String>,
    pub sprite_name: Option<String>,
    pub rect: Option<Rect>,
    pub pivot: [f32; 2],
    pub pixels_per_unit: f64,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct AnimEvent {
    pub time: f64,
    pub function_name: String,
    pub string_param: String,
    pub int_param: i64,
    pub float_param: f64,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct AnimFloatCurve {
    pub path: String,
    pub attribute: String,
    pub class_id: i64,
    pub keys: Vec<[f64; 2]>,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct AnimDetail {
    pub path: String,
    pub guid: String,
    pub name: String,
    pub sample_rate: f64,
    pub duration_sec: f64,
    pub loop_time: bool,
    pub frames: Vec<AnimFrame>,
    pub events: Vec<AnimEvent>,
    pub collider_curves: Vec<AnimFloatCurve>,
}

fn clip_of(text: &str) -> Value {
    let body = split_docs(text)
        .iter()
        .find(|d| d.class == CLASS_ANIMATION_CLIP)
        .map_or(text, |d| d.body);
    let doc = parse_yaml(body);
    doc.get("AnimationClip").cloned().unwrap_or(Value::Null)
}

fn sprite_keys(clip: &Value) -> Vec<(f64, String, String)> {
    let curves = clip.get("m_PPtrCurves").and_then(Value::as_sequence);
    curves
        .into_iter()
        .flatten()
        .filter(|c| c.get("attribute").and_then(Value::as_str) == Some(SPRITE_ATTRIBUTE))
        .flat_map(|c| {
            c.get("curve")
                .and_then(Value::as_sequence)
                .into_iter()
                .flatten()
        })
        .filter_map(|key| {
            let value = key.get("value")?;
            Some((
                key.get("time")?.as_f64()?,
                value.get("guid")?.as_str()?.to_string(),
                id_of(value.get("fileID")?)?,
            ))
        })
        .collect()
}

fn float_curves(clip: &Value) -> Vec<AnimFloatCurve> {
    ["m_FloatCurves", "m_EditorCurves"]
        .iter()
        .filter_map(|key| clip.get(*key)?.as_sequence())
        .flatten()
        .filter_map(|curve| {
            let attribute = curve.get("attribute")?.as_str()?.to_string();
            let base = attribute.split('.').next().unwrap_or_default();
            if !COLLIDER_ATTRIBUTES.contains(&base) {
                return None;
            }
            let keys = curve
                .get("curve")?
                .get("m_Curve")?
                .as_sequence()?
                .iter()
                .filter_map(|k| Some([k.get("time")?.as_f64()?, k.get("value")?.as_f64()?]))
                .collect();
            Some(AnimFloatCurve {
                path: curve.get("path").map(text_of).unwrap_or_default(),
                attribute,
                class_id: curve.get("classID").and_then(Value::as_i64).unwrap_or(0),
                keys,
            })
        })
        .collect()
}

fn events(clip: &Value) -> Vec<AnimEvent> {
    clip.get("m_Events")
        .and_then(Value::as_sequence)
        .map(|items| {
            items
                .iter()
                .map(|e| AnimEvent {
                    time: e.get("time").and_then(Value::as_f64).unwrap_or(0.0),
                    function_name: e.get("functionName").map(text_of).unwrap_or_default(),
                    string_param: e.get("data").map(text_of).unwrap_or_default(),
                    int_param: e.get("intParameter").and_then(Value::as_i64).unwrap_or(0),
                    float_param: e
                        .get("floatParameter")
                        .and_then(Value::as_f64)
                        .unwrap_or(0.0),
                })
                .collect()
        })
        .unwrap_or_default()
}

fn duration(clip: &Value, last_time: f64) -> f64 {
    let settings = clip.get("m_AnimationClipSettings");
    let at = |k: &str| settings.and_then(|s| s.get(k)).and_then(Value::as_f64);
    let span = at("m_StopTime").unwrap_or(0.0) - at("m_StartTime").unwrap_or(0.0);
    if span > 0.0 {
        span
    } else {
        last_time
    }
}

fn loop_time(clip: &Value) -> bool {
    let settings = clip.get("m_AnimationClipSettings");
    flag(settings.and_then(|s| s.get("m_LoopTime")), false)
}

fn sample_rate(clip: &Value) -> f64 {
    clip.get("m_SampleRate")
        .and_then(Value::as_f64)
        .unwrap_or(60.0)
}

fn last_time(keys: &[(f64, String, String)]) -> f64 {
    keys.iter().map(|k| k.0).fold(0.0, f64::max)
}

/// Every `.anim` under `Assets/` with its counts.
pub fn list_anims(root: &Path, index: &ProjectIndex) -> Vec<AnimSummary> {
    index
        .assets
        .par_iter()
        .filter(|a| !a.is_dir && a.path.ends_with(ANIM_EXT))
        .filter_map(|asset| {
            let text = read_yaml_asset(root, &asset.path, ANIM_EXT).ok()?;
            let clip = clip_of(&text);
            let keys = sprite_keys(&clip);
            Some(AnimSummary {
                path: asset.path.clone(),
                guid: asset.guid.clone(),
                name: clip.get("m_Name").map(text_of).unwrap_or_default(),
                sample_rate: sample_rate(&clip),
                duration_sec: duration(&clip, last_time(&keys)),
                frame_count: keys.len(),
                loop_time: loop_time(&clip),
                event_count: events(&clip).len(),
                collider_curve_count: float_curves(&clip).len(),
                size_bytes: asset.size,
            })
        })
        .collect()
}

/// Frames resolved to spritesheet rectangles, events and collider curves of the clip `rel_path`.
pub fn inspect_anim(
    root: &Path,
    index: &ProjectIndex,
    rel_path: &str,
) -> Result<AnimDetail, UnityError> {
    let text = read_yaml_asset(root, rel_path, ANIM_EXT)?;
    let asset = index
        .find_path(rel_path)
        .map(|i| &index.assets[i])
        .ok_or_else(|| invalid("path", rel_path))?;
    let clip = clip_of(&text);
    let keys = sprite_keys(&clip);
    let mut resolver = SpriteResolver::default();
    let frames = keys
        .iter()
        .enumerate()
        .map(|(frame_index, (time, guid, file_id))| {
            let sprite = resolver.resolve(root, index, guid, file_id);
            AnimFrame {
                time: *time,
                frame_index,
                guid: guid.clone(),
                file_id: file_id.clone(),
                pivot: sprite.as_ref().map_or([0.5, 0.5], |s| s.pivot),
                pixels_per_unit: sprite.as_ref().map_or(100.0, |s| s.pixels_per_unit),
                rect: sprite.as_ref().and_then(|s| s.rect.clone()),
                sprite_name: sprite.as_ref().and_then(|s| s.sprite_name.clone()),
                texture_path: sprite.map(|s| s.texture_path),
            }
        })
        .collect();
    Ok(AnimDetail {
        path: asset.path.clone(),
        guid: asset.guid.clone(),
        name: clip.get("m_Name").map(text_of).unwrap_or_default(),
        sample_rate: sample_rate(&clip),
        duration_sec: duration(&clip, last_time(&keys)),
        loop_time: loop_time(&clip),
        frames,
        events: events(&clip),
        collider_curves: float_curves(&clip),
    })
}
