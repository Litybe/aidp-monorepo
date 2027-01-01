//! Reads the model catalog and the subagent model map from the Hermes `config.yaml`.
//!
//! Only provider names, model ids, reasoning efforts and the names of the variables of `mcp_servers`
//! are extracted. The file also holds API keys: none is ever read, logged or returned.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde_yaml::Value;

/// One `provider` + `model` pair Hermes can run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogEntry {
    pub provider: String,
    pub model: String,
}

impl CatalogEntry {
    /// `provider:model`, the id Hermes accepts for a model of a given provider.
    pub fn id(&self) -> String {
        format!("{}:{}", self.provider, self.model)
    }
}

/// A `delegation.backends.model_map` option: the model and effort a subagent `option` resolves to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapOption {
    pub name: String,
    pub model: Option<String>,
    pub effort: Option<String>,
}

/// The first `config.yaml` of the Hermes folders; `None` when there is none.
pub fn config_path() -> Option<PathBuf> {
    aidp_util::paths::hermes_homes(|name| std::env::var_os(name))
        .into_iter()
        .map(|dir| dir.join("config.yaml"))
        .find(|path| path.is_file())
}

/// The `config.yaml` text; `None` when absent or unreadable.
pub fn read_config() -> Option<String> {
    std::fs::read_to_string(config_path()?).ok()
}

fn text(value: &Value) -> Option<String> {
    value
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn push(out: &mut Vec<CatalogEntry>, provider: &str, model: &str) {
    let entry = CatalogEntry {
        provider: provider.to_string(),
        model: model.to_string(),
    };
    if !out.contains(&entry) {
        out.push(entry);
    }
}

fn models_of(models: &Value) -> Vec<String> {
    match models {
        Value::Mapping(map) => map.keys().filter_map(text).collect(),
        Value::Sequence(list) => list
            .iter()
            .filter_map(|item| text(item).or_else(|| item.get("name").and_then(text)))
            .collect(),
        _ => Vec::new(),
    }
}

/// Providers and models of `providers:`, `custom_providers:` and `model:` (the default model).
pub fn parse_catalog(yaml: &str) -> Vec<CatalogEntry> {
    let Ok(root) = serde_yaml::from_str::<Value>(yaml) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if let Some(Value::Mapping(map)) = root.get("providers") {
        for (key, value) in map {
            let provider = value.get("name").and_then(text).or_else(|| text(key));
            let Some(provider) = provider else { continue };
            let models = value.get("models").map(models_of).unwrap_or_default();
            let default = value.get("default_model").and_then(text);
            for model in models.iter().chain(default.iter()) {
                push(&mut out, &provider, model);
            }
        }
    }
    if let Some(Value::Sequence(list)) = root.get("custom_providers") {
        for value in list {
            let Some(provider) = value.get("name").and_then(text) else {
                continue;
            };
            let models = value.get("models").map(models_of).unwrap_or_default();
            let single = value.get("model").and_then(text);
            for model in models.iter().chain(single.iter()) {
                push(&mut out, &provider, model);
            }
        }
    }
    if let Some(model) = root.get("model") {
        let provider = model.get("provider").and_then(text);
        let name = model.get("default").and_then(text).or_else(|| text(model));
        if let (Some(provider), Some(name)) = (provider, name) {
            push(&mut out, &provider, &name);
        }
    }
    out
}

/// The `delegation.backends.model_map.options` of the config.
pub fn parse_model_map(yaml: &str) -> Vec<MapOption> {
    let Ok(root) = serde_yaml::from_str::<Value>(yaml) else {
        return Vec::new();
    };
    let options = root
        .get("delegation")
        .and_then(|d| d.get("backends"))
        .and_then(|b| b.get("model_map"))
        .and_then(|m| m.get("options"))
        .and_then(Value::as_sequence);
    options
        .into_iter()
        .flatten()
        .filter_map(|option| {
            Some(MapOption {
                name: option.get("name").and_then(text)?,
                model: option.get("model").and_then(text),
                effort: option.get("reasoning_effort").and_then(text),
            })
        })
        .collect()
}

/// The `delegation.backends.model_map.default` option name of the config, when set.
pub fn parse_default_map_option(yaml: &str) -> Option<String> {
    let root = serde_yaml::from_str::<Value>(yaml).ok()?;
    root.get("delegation")?
        .get("backends")?
        .get("model_map")?
        .get("default")
        .and_then(text)
}

fn collect_variables(
    value: &Value,
    lookup: &dyn Fn(&str) -> Option<String>,
    found: &mut BTreeMap<String, String>,
) {
    match value {
        Value::String(text) => {
            for (name, _) in aidp_util::env::references(text) {
                if let Some(value) = lookup(name) {
                    found.insert(name.to_string(), value);
                }
            }
        }
        Value::Sequence(list) => list
            .iter()
            .for_each(|item| collect_variables(item, lookup, found)),
        Value::Mapping(map) => map
            .values()
            .for_each(|item| collect_variables(item, lookup, found)),
        _ => {}
    }
}

/// The variables `mcp_servers` names as `${NAME}`, with their value when `lookup` has one.
/// Hermes starts a stdio server without them, so the hub must be given them.
pub fn mcp_variables(
    yaml: &str,
    lookup: &dyn Fn(&str) -> Option<String>,
) -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    if let Ok(root) = serde_yaml::from_str::<Value>(yaml) {
        if let Some(servers) = root.get("mcp_servers") {
            collect_variables(servers, lookup, &mut found);
        }
    }
    found
}

/// Most bytes of a subagent transcript returned.
pub const MAX_TRANSCRIPT_BYTES: u64 = 512 * 1024;

/// Reads `requested` as UTF-8 (lossy, bounded) when it lies under `live_dir`; `None` otherwise.
pub fn read_transcript_in(live_dir: &std::path::Path, requested: &str) -> Option<String> {
    use std::io::Read;
    let root = live_dir.canonicalize().ok()?;
    let file = std::path::Path::new(requested).canonicalize().ok()?;
    if !file.starts_with(&root) || !file.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    std::fs::File::open(file)
        .ok()?
        .take(MAX_TRANSCRIPT_BYTES)
        .read_to_end(&mut bytes)
        .ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// A subagent transcript, only from Hermes' `cache/delegation/live` folder.
pub fn read_transcript(requested: &str) -> Option<String> {
    let dir = config_path()?.parent()?.join("cache/delegation/live");
    read_transcript_in(&dir, requested)
}

#[cfg(test)]
#[path = "../tests/unit/hermes_config_tests.rs"]
mod tests;
