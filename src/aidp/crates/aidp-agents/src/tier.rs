use std::collections::BTreeMap;

use crate::models::constants::model_tier::TIER_ALIASES;

/// The tier name (`low`..`fabulous`) of `tier`, which may be a legacy Claude alias; unknown names stay as they are.
pub fn canonical_tier(tier: &str) -> String {
    let lowered = tier.trim().to_ascii_lowercase();
    TIER_ALIASES
        .iter()
        .find(|(_, alias)| *alias == lowered)
        .map_or(lowered, |(name, _)| (*name).to_string())
}

/// The Claude alias of `tier` (new or legacy name); unknown names stay as they are.
pub fn claude_alias(tier: &str) -> String {
    let canonical = canonical_tier(tier);
    TIER_ALIASES
        .iter()
        .find(|(name, _)| *name == canonical)
        .map_or(canonical, |(_, alias)| (*alias).to_string())
}

/// `models` with every legacy Claude alias key renamed to its tier name; a tier name already present wins.
pub fn canonical_models(models: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    let (renamed, kept): (Vec<_>, Vec<_>) = models
        .iter()
        .partition(|(key, _)| canonical_tier(key) != key.trim().to_ascii_lowercase());
    let mut out: BTreeMap<String, String> = kept
        .into_iter()
        .map(|(key, model)| (key.clone(), model.clone()))
        .collect();
    for (key, model) in renamed {
        out.entry(canonical_tier(key))
            .or_insert_with(|| model.clone());
    }
    out
}
