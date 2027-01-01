use super::ldtk::read_ldtk;
use super::models::scenes_report::ScenesReport;
use super::scene_scan::{scene_summary, SCENE_EXT};
use super::tag_manager::read_tag_manager;
use super::ProjectIndex;
use crate::error::UnityError;
use std::collections::BTreeMap;
use std::path::Path;

const LDTK_EXT: &str = ".ldtk";

/// Sorting layers, `.unity` scenes and `.ldtk` maps of the project.
pub fn inspect_scenes_with_index(
    root: &Path,
    index: &ProjectIndex,
) -> Result<ScenesReport, UnityError> {
    let tag_manager = read_tag_manager(root);
    let names: BTreeMap<String, String> = tag_manager
        .sorting_layers
        .iter()
        .map(|l| (l.unique_id.clone(), l.name.clone()))
        .collect();
    let mut scenes = Vec::new();
    let mut ldtk_maps = Vec::new();
    for (at, asset) in index.assets.iter().enumerate().filter(|(_, a)| !a.is_dir) {
        if asset.path.ends_with(SCENE_EXT) {
            scenes.push(scene_summary(root, index, at, &names));
        } else if asset.path.ends_with(LDTK_EXT) {
            ldtk_maps.push(read_ldtk(root, &asset.path, asset.size));
        }
    }
    scenes.sort_by(|a, b| a.path.cmp(&b.path));
    ldtk_maps.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(ScenesReport {
        tag_manager,
        scenes,
        ldtk_maps,
    })
}

pub fn inspect_scenes(root: &Path) -> Result<ScenesReport, UnityError> {
    inspect_scenes_with_index(root, &ProjectIndex::build(root)?)
}
