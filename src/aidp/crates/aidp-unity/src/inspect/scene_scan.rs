//! What one `.unity` scene holds.

use super::models::scene_summary::SceneSummary;
use super::units::{
    read_yaml_asset, script_is_missing, split_docs, CLASS_GAME_OBJECT, CLASS_MONO_BEHAVIOUR,
    CLASS_SPRITE_RENDERER,
};
use super::ProjectIndex;
use regex::Regex;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::LazyLock;

pub(super) const SCENE_EXT: &str = ".unity";
const CLASS_TILEMAP_RENDERER: u32 = 483_693_784;
const LIGHT_MARKERS: [&str; 3] = ["Light2D", "m_LightType", "m_Light2DProvider"];

static SORTING_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"m_SortingLayerID: (-?\d+)").unwrap_or_else(|_| unreachable!("static pattern"))
});
static SCRIPT_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"m_Script: \{fileID: (-?\d+)(?:, guid: ([0-9a-f]{32}))?")
        .unwrap_or_else(|_| unreachable!("static pattern"))
});

pub(super) fn scene_summary(
    root: &Path,
    index: &ProjectIndex,
    at: usize,
    names: &BTreeMap<String, String>,
) -> SceneSummary {
    let asset = &index.assets[at];
    let (text, error) = match read_yaml_asset(root, &asset.path, SCENE_EXT) {
        Ok(text) => (text, None),
        Err(error) => (String::new(), Some(error.to_string())),
    };
    let mut scene = SceneSummary {
        path: asset.path.clone(),
        guid: asset.guid.clone(),
        size_bytes: asset.size,
        game_object_count: 0,
        sprite_renderer_count: 0,
        tilemap_count: 0,
        light2d_count: 0,
        missing_script_count: 0,
        sorting_layer_usage: BTreeMap::new(),
        error,
    };
    for doc in split_docs(&text).iter().filter(|d| !d.stripped) {
        match doc.class {
            CLASS_GAME_OBJECT => scene.game_object_count += 1,
            CLASS_SPRITE_RENDERER | CLASS_TILEMAP_RENDERER => {
                if doc.class == CLASS_SPRITE_RENDERER {
                    scene.sprite_renderer_count += 1;
                } else {
                    scene.tilemap_count += 1;
                }
                let id = SORTING_RE
                    .captures(doc.body)
                    .and_then(|c| c[1].parse::<i64>().ok())
                    .map_or(0, |id| id.rem_euclid(1 << 32))
                    .to_string();
                let name = names.get(&id).cloned().unwrap_or_else(|| format!("#{id}"));
                *scene.sorting_layer_usage.entry(name).or_default() += 1;
            }
            CLASS_MONO_BEHAVIOUR => {
                if LIGHT_MARKERS.iter().any(|m| doc.body.contains(m)) {
                    scene.light2d_count += 1;
                }
                let missing = SCRIPT_RE.captures(doc.body).is_some_and(|c| {
                    match c.get(2).map(|g| g.as_str()) {
                        Some(guid) => script_is_missing(guid, index),
                        None => &c[1] == "0",
                    }
                });
                scene.missing_script_count += usize::from(missing);
            }
            _ => {}
        }
    }
    scene
}
