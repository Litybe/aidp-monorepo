//! MCP servers, skills and commands of the coding agents of this machine, read from their files.
//! Nothing is started, and no `env`, `headers` or secret value leaves this module.

use crate::models::agent_command::AgentCommand;
use crate::models::agent_mcp_server::AgentMcpServer;
use crate::models::agent_mcp_status::AgentMcpStatus;
use crate::models::agent_skill::AgentSkill;
use crate::models::agent_tools::AgentTools;
use crate::models::constants::agent_tools::*;
use crate::models::constants::hermes_home::HERMES_DIR;
use crate::models::constants::mcp_servers::{
    KEY_ARGS, KEY_COMMAND, KEY_DISABLED, KEY_ENV, KEY_TYPE, KEY_URL,
};
use crate::models::constants::slash_commands::*;
use crate::models::enums::agent_kind::AgentKind;
use crate::models::enums::agent_mcp_state::AgentMcpState;
use crate::slash_commands::{command_files, frontmatter, read_bounded, read_config};
use aidp_agents::{McpServerConfig, McpTransport};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// Where to read, and what the environment of the daemon defines.
pub struct AgentToolsSources<'a> {
    pub cwd: &'a Path,
    /// Highest directory searched above `cwd`; the filesystem root when absent.
    pub boundary: Option<&'a Path>,
    pub home: Option<&'a Path>,
    pub local_app_data: Option<&'a Path>,
    pub registered_servers: Vec<McpServerConfig>,
    pub variable_defined: &'a dyn Fn(&str) -> bool,
}

/// Every source that is missing or unreadable is left out; the others still answer.
pub fn collect(sources: &AgentToolsSources) -> AgentTools {
    AgentTools {
        mcp_servers: mcp_servers(sources),
        skills: skills(sources),
        commands: commands(sources),
    }
}

/// `cwd` then its parents, up to the boundary.
fn project_directories<'a>(sources: &AgentToolsSources<'a>) -> impl Iterator<Item = &'a Path> {
    let boundary = sources.boundary;
    sources
        .cwd
        .ancestors()
        .take_while(move |directory| boundary.is_none_or(|limit| directory.starts_with(limit)))
}

pub(crate) fn read_json(path: &Path) -> Option<Value> {
    serde_json::from_str(&read_config(path)?).ok()
}

pub(crate) fn read_yaml(path: &Path) -> Option<Value> {
    serde_yaml::from_str(&read_config(path)?).ok()
}

fn object<'a>(value: Option<&'a Value>, key: &str) -> Option<&'a Map<String, Value>> {
    value?.get(key)?.as_object()
}

fn strings<'a>(value: Option<&'a Value>, key: &str) -> impl Iterator<Item = &'a str> {
    value
        .and_then(|v| v.get(key))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
}

fn path_key(path: &str) -> String {
    let key = path.replace('\\', "/").trim_end_matches('/').to_string();
    if cfg!(windows) {
        key.to_lowercase()
    } else {
        key
    }
}

fn claude_project<'a>(user: Option<&'a Value>, directory: &Path) -> Option<&'a Value> {
    let wanted = path_key(&directory.to_string_lossy());
    object(user, KEY_PROJECTS)?
        .iter()
        .find(|(key, _)| path_key(key) == wanted)
        .map(|(_, entry)| entry)
}

/// Approvals of `.mcp.json` servers and variables Claude adds to the environment.
#[derive(Default)]
struct ClaudeSettings {
    enabled: BTreeSet<String>,
    disabled: BTreeSet<String>,
    enable_all: bool,
    variables: BTreeSet<String>,
}

impl ClaudeSettings {
    fn absorb(&mut self, document: Option<&Value>) {
        self.enabled
            .extend(strings(document, KEY_ENABLED_MCPJSON).map(str::to_string));
        self.disabled
            .extend(strings(document, KEY_DISABLED_MCPJSON).map(str::to_string));
        self.enable_all |= document
            .and_then(|d| d.get(KEY_ENABLE_ALL_MCPJSON))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if let Some(variables) = object(document, KEY_ENV) {
            self.variables.extend(variables.keys().cloned());
        }
    }

    fn read(sources: &AgentToolsSources, user: Option<&Value>) -> Self {
        let mut settings = Self::default();
        let directories: BTreeSet<&Path> =
            project_directories(sources).chain(sources.home).collect();
        for directory in directories {
            settings.absorb(claude_project(user, directory));
            for file in CLAUDE_SETTINGS_FILES {
                settings.absorb(read_json(&directory.join(CLAUDE_DIR).join(file)).as_ref());
            }
        }
        settings
    }

    /// The approvals written in the user's own files: a repository cannot approve its servers.
    fn read_user(sources: &AgentToolsSources, user: Option<&Value>) -> Self {
        let mut settings = Self::default();
        for directory in project_directories(sources) {
            settings.absorb(claude_project(user, directory));
        }
        if let Some(home) = sources.home {
            for file in CLAUDE_SETTINGS_FILES {
                settings.absorb(read_json(&home.join(CLAUDE_DIR).join(file)).as_ref());
            }
        }
        settings
    }

    fn rejection(&self, name: &str) -> Option<String> {
        if self.disabled.contains(name) {
            Some(REFUSED_SERVER.to_string())
        } else if self.enable_all || self.enabled.contains(name) {
            None
        } else {
            Some(PENDING_APPROVAL.to_string())
        }
    }
}

#[derive(Default)]
struct Merged(BTreeMap<String, AgentMcpServer>);

impl Merged {
    fn server(
        &mut self,
        name: &str,
        transport: McpTransport,
        target: String,
    ) -> &mut AgentMcpServer {
        self.0
            .entry(name.to_string())
            .or_insert_with(|| AgentMcpServer {
                name: name.to_string(),
                transport,
                target,
                agents: Vec::new(),
                tools: None,
            })
    }

    /// The first entry of an agent for a name wins, so scopes are added by precedence.
    fn add(&mut self, agent: AgentKind, name: &str, entry: &Value, reason: Option<String>) {
        let (transport, target) = transport_and_target(entry);
        let server = self.server(name, transport, target);
        if server.agents.iter().any(|status| status.agent == agent) {
            return;
        }
        let state = match reason {
            Some(_) => AgentMcpState::ToFix,
            None => AgentMcpState::Active,
        };
        server.agents.push(AgentMcpStatus {
            agent,
            state,
            reason,
        });
    }
}

fn transport_and_target(entry: &Value) -> (McpTransport, String) {
    let text = |key: &str| entry.get(key).and_then(Value::as_str);
    let url = text(KEY_URL).or_else(|| text(KEY_SERVER_URL));
    let http = match text(KEY_TYPE) {
        Some(kind) => kind != "stdio",
        None => url.is_some(),
    };
    if http {
        return (McpTransport::Http, shown_url(url.unwrap_or_default()));
    }
    let words = text(KEY_COMMAND)
        .into_iter()
        .chain(strings(Some(entry), KEY_ARGS));
    (McpTransport::Stdio, shown_command(words))
}

/// A name made of path or package characters only: nothing with a space, `=`, `:` or a quote.
fn is_plain_name(word: &str) -> bool {
    !word.is_empty()
        && word.len() <= MAX_NAME_LENGTH
        && word
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "@._/-".contains(c))
}

/// Scheme, host and port, then the path only when it is a usual endpoint.
fn shown_url(url: &str) -> String {
    let (scheme, rest) = match url.split_once(SCHEME_SEPARATOR) {
        Some((scheme, rest)) => (format!("{scheme}{SCHEME_SEPARATOR}"), rest),
        None => (String::new(), url),
    };
    let (authority, tail) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
    let host = authority.rsplit('@').next().unwrap_or_default();
    let (name, port) = host.split_once(':').unwrap_or((host, ""));
    let named = !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ".-".contains(c));
    if !named || !port.chars().all(|c| c.is_ascii_digit()) || tail.contains('@') {
        return HIDDEN.to_string();
    }
    let path = tail.split(['?', '#']).next().unwrap_or_default();
    let usual = path
        .split('/')
        .all(|segment| segment.is_empty() || ENDPOINT_SEGMENTS.contains(&segment));
    match usual {
        true => format!("{scheme}{host}{path}"),
        false => format!("{scheme}{host}/{HIDDEN}"),
    }
}

/// The program, then the script or package it runs. Every other argument stays in the daemon.
fn shown_command<'a>(mut words: impl Iterator<Item = &'a str>) -> String {
    let file_name = |word: &'a str| word.rsplit(['/', '\\']).next().unwrap_or_default();
    let program = words.next().map(file_name).unwrap_or_default();
    if !is_plain_name(program) {
        return HIDDEN.to_string();
    }
    let args: Vec<&str> = words.collect();
    let stem = program.split('.').next().unwrap_or_default();
    let runs = if PACKAGE_RUNNERS.contains(&stem) {
        args.iter()
            .find(|arg| !RUNNER_SWITCHES.contains(arg))
            .copied()
            .filter(|package| !package.starts_with('-') && is_plain_name(package))
    } else {
        args.iter()
            .filter(|arg| !arg.contains(SCHEME_SEPARATOR))
            .map(|arg| file_name(arg))
            .find(|name| {
                is_plain_name(name) && SCRIPT_SUFFIXES.iter().any(|end| name.ends_with(end))
            })
    };
    match runs {
        Some(runs) => format!("{program} {runs}"),
        None => program.to_string(),
    }
}

fn referenced_variables(value: &Value, found: &mut BTreeSet<String>) {
    match value {
        Value::String(text) => {
            for part in text.split(VARIABLE_OPEN).skip(1) {
                let Some((name, _)) = part.split_once(VARIABLE_CLOSE) else {
                    continue;
                };
                let identifier =
                    !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
                if identifier {
                    found.insert(name.to_string());
                }
            }
        }
        Value::Array(values) => values.iter().for_each(|v| referenced_variables(v, found)),
        Value::Object(map) => map.values().for_each(|v| referenced_variables(v, found)),
        _ => {}
    }
}

fn missing_variables(
    sources: &AgentToolsSources,
    entry: &Value,
    agent_variables: &BTreeSet<String>,
) -> Option<String> {
    let mut referenced = BTreeSet::new();
    referenced_variables(entry, &mut referenced);
    referenced.retain(|name| !agent_variables.contains(name) && !(sources.variable_defined)(name));
    let names: Vec<String> = referenced.into_iter().collect();
    (!names.is_empty()).then(|| format!("{MISSING_VARIABLE} {}", names.join(", ")))
}

pub(crate) fn is_off(entry: &Value) -> bool {
    entry.get(KEY_ENABLED).and_then(Value::as_bool) == Some(false)
        || entry.get(KEY_DISABLED).and_then(Value::as_bool) == Some(true)
}

fn add_servers(
    merged: &mut Merged,
    sources: &AgentToolsSources,
    agent: AgentKind,
    servers: Option<&Map<String, Value>>,
    variables: &BTreeSet<String>,
) {
    for (name, entry) in servers.into_iter().flatten() {
        if !is_off(entry) {
            let reason = missing_variables(sources, entry, variables);
            merged.add(agent, name, entry, reason);
        }
    }
}

fn claude_servers(merged: &mut Merged, sources: &AgentToolsSources) {
    let user = sources
        .home
        .and_then(|home| read_json(&home.join(CLAUDE_JSON_FILE)));
    let settings = ClaudeSettings::read(sources, user.as_ref());
    let agent = AgentKind::Claude;
    let local = claude_project(user.as_ref(), sources.cwd);
    add_servers(
        merged,
        sources,
        agent,
        object(local, KEY_MCP_SERVERS),
        &settings.variables,
    );
    for directory in project_directories(sources) {
        let project = read_json(&directory.join(MCP_JSON_FILE));
        for (name, entry) in object(project.as_ref(), KEY_MCP_SERVERS)
            .into_iter()
            .flatten()
        {
            let reason = settings
                .rejection(name)
                .or_else(|| missing_variables(sources, entry, &settings.variables));
            merged.add(agent, name, entry, reason);
        }
    }
    add_servers(
        merged,
        sources,
        agent,
        object(user.as_ref(), KEY_MCP_SERVERS),
        &settings.variables,
    );
}

/// The servers a Claude session of `sources.cwd` gets beyond the user ones: its local scope,
/// then the approved entries of the `.mcp.json` files.
pub(crate) fn approved_claude_servers(sources: &AgentToolsSources) -> Vec<(String, Value)> {
    let user = sources
        .home
        .and_then(|home| read_json(&home.join(CLAUDE_JSON_FILE)));
    let refusals = ClaudeSettings::read(sources, user.as_ref()).disabled;
    let approvals = ClaudeSettings::read_user(sources, user.as_ref());
    let mut approved: Vec<(String, Value)> = Vec::new();
    for (name, entry) in object(claude_project(user.as_ref(), sources.cwd), KEY_MCP_SERVERS)
        .into_iter()
        .flatten()
    {
        approved.push((name.clone(), entry.clone()));
    }
    for directory in project_directories(sources) {
        let project = read_json(&directory.join(MCP_JSON_FILE));
        for (name, entry) in object(project.as_ref(), KEY_MCP_SERVERS)
            .into_iter()
            .flatten()
        {
            if !refusals.contains(name) && approvals.rejection(name).is_none() {
                approved.push((name.clone(), entry.clone()));
            }
        }
    }
    approved
}

fn dotenv_names(path: &Path) -> BTreeSet<String> {
    read_config(path)
        .unwrap_or_default()
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .filter_map(|line| line.split_once('='))
        .map(|(name, _)| name.trim().to_string())
        .collect()
}

fn mcp_servers(sources: &AgentToolsSources) -> Vec<AgentMcpServer> {
    let mut merged = Merged::default();
    claude_servers(&mut merged, sources);
    let hermes = sources.local_app_data.map(|local| local.join(HERMES_DIR));
    if let Some(hermes) = &hermes {
        let config = read_yaml(&hermes.join(HERMES_CONFIG_FILE));
        add_servers(
            &mut merged,
            sources,
            AgentKind::Hermes,
            object(config.as_ref(), KEY_MCP_SERVERS_YAML),
            &dotenv_names(&hermes.join(HERMES_ENV_FILE)),
        );
    }
    if let Some(home) = sources.home {
        let path = home
            .join(GEMINI_DIR)
            .join(GEMINI_CONFIG_DIR)
            .join(ANTIGRAVITY_MCP_FILE);
        let config = read_json(&path);
        add_servers(
            &mut merged,
            sources,
            AgentKind::Agy,
            object(config.as_ref(), KEY_MCP_SERVERS),
            &BTreeSet::new(),
        );
    }
    for server in &sources.registered_servers {
        let target = match server.transport {
            McpTransport::Http => shown_url(server.url.as_deref().unwrap_or_default()),
            McpTransport::Stdio => shown_command(
                server
                    .command
                    .iter()
                    .chain(&server.args)
                    .map(String::as_str),
            ),
        };
        merged.server(&server.name, server.transport, target);
    }
    let cache =
        hermes.and_then(|h| read_json(&h.join(HERMES_CACHE_DIR).join(HERMES_SCHEMA_CACHE_FILE)));
    merged
        .0
        .into_values()
        .map(|mut server| {
            server.tools = cache
                .as_ref()
                .and_then(|c| c.get(&server.name)?.get(KEY_TOOLS)?.as_array())
                .map(|tools| {
                    tools
                        .iter()
                        .filter_map(|tool| tool.get(KEY_NAME)?.as_str().map(str::to_string))
                        .collect()
                });
            server
        })
        .collect()
}

/// The `SKILL.md` files under `root`; a skill folder is not searched further, hidden folders never.
fn skill_manifests(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![(root.to_path_buf(), 0usize)];
    let mut visited = 0;
    while let Some((directory, depth)) = pending.pop() {
        let manifest = directory.join(SKILL_MANIFEST);
        if depth > 0 && manifest.is_file() {
            found.push(manifest);
            continue;
        }
        let Ok(entries) = std::fs::read_dir(&directory) else {
            continue;
        };
        for entry in entries.flatten() {
            let hidden = entry.file_name().to_string_lossy().starts_with('.');
            if !hidden && depth < MAX_SKILL_DEPTH && visited < MAX_ENTRIES && entry.path().is_dir()
            {
                visited += 1;
                pending.push((entry.path(), depth + 1));
            }
        }
    }
    found.sort();
    found
}

fn expand_directory(sources: &AgentToolsSources, raw: &str) -> Option<PathBuf> {
    match raw.strip_prefix(HOME_PREFIX) {
        Some(rest) => Some(sources.home?.join(rest.trim_start_matches(['/', '\\']))),
        None => Some(PathBuf::from(raw)),
    }
}

fn field(meta: Option<&serde_yaml::Value>, key: &str) -> Option<String> {
    let text = meta?.get(key)?.as_str()?.trim();
    (!text.is_empty()).then(|| text.to_string())
}

fn skills(sources: &AgentToolsSources) -> Vec<AgentSkill> {
    let mut roots: Vec<(AgentKind, PathBuf)> = project_directories(sources)
        .chain(sources.home)
        .map(|directory| {
            (
                AgentKind::Claude,
                directory.join(CLAUDE_DIR).join(SKILLS_DIR),
            )
        })
        .collect();
    let mut hidden_from_hermes = BTreeSet::new();
    if let Some(local) = sources.local_app_data {
        let hermes = local.join(HERMES_DIR);
        roots.push((AgentKind::Hermes, hermes.join(SKILLS_DIR)));
        let config = read_yaml(&hermes.join(HERMES_CONFIG_FILE));
        let section = config.as_ref().and_then(|c| c.get(KEY_SKILLS));
        hidden_from_hermes.extend(strings(section, KEY_DISABLED).map(str::to_string));
        roots.extend(
            strings(section, KEY_EXTERNAL_DIRS)
                .filter_map(|raw| expand_directory(sources, raw))
                .map(|directory| (AgentKind::Hermes, directory)),
        );
    }
    if let Some(home) = sources.home {
        let gemini = home.join(GEMINI_DIR);
        roots.push((
            AgentKind::Agy,
            gemini.join(GEMINI_CONFIG_DIR).join(SKILLS_DIR),
        ));
        roots.push((AgentKind::Agy, gemini.join(SKILLS_DIR)));
    }
    let mut merged: BTreeMap<String, (Option<String>, BTreeSet<AgentKind>)> = BTreeMap::new();
    for (agent, root) in roots {
        for path in skill_manifests(&root) {
            let Some(content) = read_bounded(&path) else {
                continue;
            };
            let meta = frontmatter(&content);
            let folder = path.parent().and_then(Path::file_name);
            let Some(name) = field(meta.as_ref(), FRONTMATTER_NAME)
                .or_else(|| Some(folder?.to_string_lossy().into_owned()))
            else {
                continue;
            };
            if agent == AgentKind::Hermes && hidden_from_hermes.contains(&name) {
                continue;
            }
            let slot = merged.entry(name).or_default();
            if slot.0.is_none() {
                slot.0 = field(meta.as_ref(), FRONTMATTER_DESCRIPTION);
            }
            slot.1.insert(agent);
        }
    }
    merged
        .into_iter()
        .map(|(name, (description, agents))| AgentSkill {
            name,
            description,
            agents: agents.into_iter().collect(),
        })
        .collect()
}

fn commands(sources: &AgentToolsSources) -> Vec<AgentCommand> {
    let mut merged: BTreeMap<String, Option<String>> = BTreeMap::new();
    for directory in std::iter::once(sources.cwd).chain(sources.home) {
        for (name, path) in command_files(&directory.join(CLAUDE_DIR).join(COMMANDS_DIR)) {
            let description = read_bounded(&path)
                .and_then(|content| field(frontmatter(&content).as_ref(), FRONTMATTER_DESCRIPTION));
            let slot = merged.entry(name).or_default();
            if slot.is_none() {
                *slot = description;
            }
        }
    }
    merged
        .into_iter()
        .map(|(name, description)| AgentCommand { name, description })
        .collect()
}

#[cfg(test)]
#[path = "../tests/unit/agent_tools_tests.rs"]
mod tests;
