//! Skills, slash commands and MCP servers a session can use, merged from its events and the disk.
//! Every directory walk is bounded in depth and in entries.

use crate::models::constants::hermes_home::{HERMES_DIR, HERMES_HOME_DIR, LOCAL_APP_DATA_ENV};
use crate::models::constants::slash_commands::*;
use crate::models::enums::slash_command_kind::SlashCommandKind;
use crate::models::slash_command_item::SlashCommandItem;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

type Merged = BTreeMap<(SlashCommandKind, String), Option<String>>;

/// The directories and names one session is resolved against.
pub struct SlashCommandSources<'a> {
    pub cwd: &'a Path,
    pub home: Option<&'a Path>,
    pub local_app_data: Option<&'a Path>,
    /// `$HERMES_HOME`: when set, the only Hermes folder read.
    pub hermes_home: Option<&'a Path>,
    pub registered_servers: Vec<String>,
}

/// The `LOCALAPPDATA` directory of the daemon, when set.
pub fn local_app_data() -> Option<PathBuf> {
    std::env::var_os(LOCAL_APP_DATA_ENV).map(PathBuf::from)
}

/// The `HERMES_HOME` directory of the daemon, when set and not empty.
pub fn hermes_home_override() -> Option<PathBuf> {
    std::env::var_os(aidp_util::env::HERMES_HOME_ENV)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

/// Merges events and disk, deduplicated by kind and name, sorted by name (case-insensitive) then kind.
pub fn collect(events: &[Value], sources: &SlashCommandSources) -> Vec<SlashCommandItem> {
    collect_for_provider(events, sources, None)
}

/// Same as [`collect`], adding provider built-in commands such as `compact` for providers that support them.
pub fn collect_for_provider(
    events: &[Value],
    sources: &SlashCommandSources,
    provider: Option<&str>,
) -> Vec<SlashCommandItem> {
    let mut merged = Merged::new();
    from_events(events, &mut merged);
    if provider == Some(PROVIDER_CLAUDE) {
        add(
            &mut merged,
            SlashCommandKind::Command,
            COMPACT_COMMAND,
            Some(COMPACT_DESCRIPTION),
        );
    }
    let cwd = sources.cwd;
    let mut skill_roots = vec![
        cwd.join(CLAUDE_DIR).join(SKILLS_DIR),
        cwd.join(AGENTS_DIR).join(SKILLS_DIR),
    ];
    let mut command_roots = vec![cwd.join(CLAUDE_DIR).join(COMMANDS_DIR)];
    if let Some(home) = sources.home {
        skill_roots.push(home.join(CLAUDE_DIR).join(SKILLS_DIR));
        skill_roots.push(home.join(AGENTS_DIR).join(SKILLS_DIR));
        skill_roots.push(home.join(HERMES_HOME_DIR).join(SKILLS_DIR));
        command_roots.push(home.join(CLAUDE_DIR).join(COMMANDS_DIR));
    }
    if let Some(local) = sources.local_app_data {
        skill_roots.push(local.join(HERMES_DIR).join(SKILLS_DIR));
    }
    for root in &skill_roots {
        disk_skills(root, &mut merged);
    }
    for root in &command_roots {
        disk_commands(root, &mut merged);
    }
    for name in &sources.registered_servers {
        add(&mut merged, SlashCommandKind::Mcp, name, None);
    }
    disk_mcp(sources, &mut merged);
    let mut items: Vec<SlashCommandItem> = merged
        .into_iter()
        .map(|((kind, name), description)| SlashCommandItem {
            name,
            kind,
            description,
        })
        .collect();
    items.sort_by_cached_key(|item| (item.name.to_lowercase(), item.kind));
    items
}

fn add(merged: &mut Merged, kind: SlashCommandKind, name: &str, description: Option<&str>) {
    let name = name.trim();
    if name.is_empty() {
        return;
    }
    let description = description.map(str::trim).filter(|text| !text.is_empty());
    let slot = merged.entry((kind, name.to_string())).or_default();
    if slot.is_none() {
        *slot = description.map(str::to_string);
    }
}

fn text<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Value::as_str)
}

fn from_events(events: &[Value], merged: &mut Merged) {
    for event in events
        .iter()
        .filter(|e| text(e, KEY_KIND) == Some(KIND_SYSTEM))
    {
        let lists = [
            (
                KEY_SLASH_COMMANDS,
                SlashCommandKind::Command,
                KEY_DESCRIPTION,
            ),
            (KEY_SKILLS, SlashCommandKind::Skill, KEY_DESCRIPTION),
            (KEY_MCP_SERVERS, SlashCommandKind::Mcp, KEY_STATUS),
        ];
        for (key, kind, description_key) in lists {
            let Some(entries) = event.get(key).and_then(Value::as_array) else {
                continue;
            };
            for entry in entries {
                match entry.as_str() {
                    Some(name) => add(merged, kind, name, None),
                    None => {
                        if let Some(name) = text(entry, KEY_NAME) {
                            add(merged, kind, name, text(entry, description_key));
                        }
                    }
                }
            }
        }
    }
}

/// Files and directories under `root` up to [`MAX_DEPTH`] levels, with their depth, at most [`MAX_ENTRIES`].
fn walk(root: &Path) -> Vec<(PathBuf, usize)> {
    let mut found = Vec::new();
    let mut pending = vec![(root.to_path_buf(), 0usize)];
    while let Some((dir, depth)) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            if found.len() >= MAX_ENTRIES {
                return found;
            }
            let path = entry.path();
            if path.is_dir() && depth + 1 < MAX_DEPTH {
                pending.push((path.clone(), depth + 1));
            }
            found.push((path, depth + 1));
        }
    }
    found
}

pub(crate) fn read_bounded(path: &Path) -> Option<String> {
    aidp_util::fs::read_text_capped(path, MAX_FILE_BYTES).ok()
}

/// An agent configuration file: `~/.claude.json` alone outgrows the cap of a skill file.
pub(crate) fn read_config(path: &Path) -> Option<String> {
    aidp_util::fs::read_text_capped(path, MAX_CONFIG_BYTES).ok()
}

pub(crate) fn frontmatter(content: &str) -> Option<serde_yaml::Value> {
    serde_yaml::from_str(aidp_util::text::split_frontmatter(content)?.0).ok()
}

fn disk_skills(root: &Path, merged: &mut Merged) {
    for (path, _) in walk(root) {
        if path.file_name().and_then(|n| n.to_str()) != Some(SKILL_MANIFEST) {
            continue;
        }
        let Some(content) = read_bounded(&path) else {
            continue;
        };
        let meta = frontmatter(&content);
        let field = |key: &str| {
            meta.as_ref()
                .and_then(|m| m.get(key))
                .and_then(serde_yaml::Value::as_str)
                .map(str::to_string)
        };
        let folder = path
            .parent()
            .and_then(Path::file_name)
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        let name = field(FRONTMATTER_NAME).unwrap_or_else(|| folder.to_string());
        add(
            merged,
            SlashCommandKind::Skill,
            &name,
            field(FRONTMATTER_DESCRIPTION).as_deref(),
        );
    }
}

/// The command files under `root`, named `namespace:stem` below a sub-folder.
pub(crate) fn command_files(root: &Path) -> Vec<(String, PathBuf)> {
    let mut found = Vec::new();
    for (path, _) in walk(root) {
        let is_markdown =
            path.is_file() && path.extension().and_then(|e| e.to_str()) == Some(MARKDOWN_EXTENSION);
        let Some(stem) = path
            .file_stem()
            .and_then(|s| s.to_str())
            .filter(|_| is_markdown)
        else {
            continue;
        };
        let namespace = path
            .parent()
            .filter(|parent| *parent != root)
            .and_then(Path::file_name)
            .and_then(|n| n.to_str());
        let name = match namespace {
            Some(namespace) => format!("{namespace}{COMMAND_NAMESPACE_SEPARATOR}{stem}"),
            None => stem.to_string(),
        };
        found.push((name, path));
    }
    found
}

fn disk_commands(root: &Path, merged: &mut Merged) {
    for (name, _) in command_files(root) {
        add(merged, SlashCommandKind::Command, &name, None);
    }
}

fn json_servers(value: &Value, merged: &mut Merged) {
    if let Some(servers) = value.get(KEY_MCP_SERVERS).and_then(Value::as_object) {
        for name in servers.keys() {
            add(merged, SlashCommandKind::Mcp, name, None);
        }
    }
}

/// A JSON config file within the size cap of [`read_config`]; one that does not parse is logged.
pub(crate) fn read_json(path: &Path) -> Option<Value> {
    serde_json::from_str(&read_config(path)?)
        .inspect_err(|error| tracing::warn!("{} cannot be read: {error}", path.display()))
        .ok()
}

fn yaml_servers(path: &Path, merged: &mut Merged) {
    let Some(document) =
        read_config(path).and_then(|t| serde_yaml::from_str::<serde_yaml::Value>(&t).ok())
    else {
        return;
    };
    if let Some(servers) = document
        .get(KEY_MCP_SERVERS_YAML)
        .and_then(serde_yaml::Value::as_mapping)
    {
        for name in servers.keys().filter_map(serde_yaml::Value::as_str) {
            add(merged, SlashCommandKind::Mcp, name, None);
        }
    }
}

fn disk_mcp(sources: &SlashCommandSources, merged: &mut Merged) {
    if let Some(project) = read_json(&sources.cwd.join(MCP_JSON_FILE)) {
        json_servers(&project, merged);
    }
    if let Some(home) = sources.home {
        if sources.hermes_home.is_none() {
            yaml_servers(&home.join(HERMES_HOME_DIR).join(HERMES_CONFIG_FILE), merged);
        }
        if let Some(user) = read_json(&home.join(CLAUDE_JSON_FILE)) {
            json_servers(&user, merged);
            let cwd_key = sources.cwd.to_string_lossy();
            if let Some(entry) = user.get(KEY_PROJECTS).and_then(|p| p.get(cwd_key.as_ref())) {
                json_servers(entry, merged);
            }
        }
    }
    let local = sources.local_app_data.map(|dir| dir.join(HERMES_DIR));
    if let Some(dir) = sources.hermes_home.map(Path::to_path_buf).or(local) {
        yaml_servers(&dir.join(HERMES_CONFIG_FILE), merged);
    }
}

#[cfg(test)]
#[path = "../tests/unit/slash_commands_tests.rs"]
mod tests;
