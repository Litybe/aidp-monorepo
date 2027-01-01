use super::models::prefab_detail::PrefabDetail;
use super::models::prefab_summary::PrefabSummary;
use super::prefab_gizmos::build_gizmos;
use super::prefab_nodes::{
    build_nodes, load_docs, missing_scripts, names, overrides_of, PREFAB_EXT,
};
use super::units::invalid;
use super::ProjectIndex;
use crate::error::UnityError;
use rayon::prelude::*;
use std::path::Path;

/// Every prefab under `Assets/` with its counts.
pub fn list_prefabs(root: &Path, index: &ProjectIndex) -> Vec<PrefabSummary> {
    index
        .assets
        .par_iter()
        .filter(|a| !a.is_dir && a.path.ends_with(PREFAB_EXT))
        .map(|asset| {
            let (docs, error) = match load_docs(root, &asset.path) {
                Ok(docs) => (docs, None),
                Err(error) => (Vec::new(), Some(error.to_string())),
            };
            let nodes = build_nodes(&docs, index);
            let (root_name, is_variant, source_prefab_path) =
                names(&docs, &nodes, &asset.path, index);
            PrefabSummary {
                path: asset.path.clone(),
                guid: asset.guid.clone(),
                root_name,
                is_variant,
                source_prefab_path,
                game_object_count: nodes.len(),
                component_count: nodes.iter().map(|n| n.components.len()).sum(),
                missing_script_count: missing_scripts(&nodes),
                size_bytes: asset.size,
                error,
            }
        })
        .collect()
}

/// The hierarchy, overrides and 2D gizmos of the prefab `rel_path`.
pub fn inspect_prefab(
    root: &Path,
    index: &ProjectIndex,
    rel_path: &str,
) -> Result<PrefabDetail, UnityError> {
    let docs = load_docs(root, rel_path)?;
    let asset = index
        .find_path(rel_path)
        .map(|i| &index.assets[i])
        .ok_or_else(|| invalid("path", rel_path))?;
    let nodes = build_nodes(&docs, index);
    let (root_name, is_variant, source_prefab_path) = names(&docs, &nodes, rel_path, index);
    Ok(PrefabDetail {
        path: asset.path.clone(),
        guid: asset.guid.clone(),
        root_name,
        is_variant,
        source_prefab_path,
        missing_script_count: missing_scripts(&nodes),
        overrides: overrides_of(&docs, index),
        gizmos: build_gizmos(root, index, &docs, &nodes),
        nodes,
    })
}
