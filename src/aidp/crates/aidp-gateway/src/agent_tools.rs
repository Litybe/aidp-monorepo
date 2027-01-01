//! MCP servers, skills and commands of the coding agents of this machine, read from their files.
//! Nothing is started, and no `env`, `headers` or secret value leaves this module.

use crate::mcp_entry;
use crate::models::agent_command::AgentCommand;
use crate::models::agent_mcp_server::AgentMcpServer;
use crate::models::agent_mcp_status::AgentMcpStatus;
use crate::models::agent_skill::AgentSkill;
use crate::models::agent_tools::AgentTools;
use crate::models::constants::agent_tools::*;
use crate::models::constants::mcp_servers::KEY_DISABLED;
use crate::models::constants::mcp_servers::MCP_FILE;
use crate::models::constants::slash_commands::*;
use crate::models::enums::agent_kind::AgentKind;
use crate::models::enums::agent_mcp_state::AgentMcpState;
use crate::skill_discovery::{self, field};
use crate::slash_commands::{command_files, frontmatter, read_bounded, read_config, read_json};
use aidp_agents::config::CLAUDE_HOME_JSON;
use aidp_agents::models::constants::mcp::ARGS_KEY;
use aidp_agents::models::constants::mcp::COMMAND_KEY;
use aidp_agents::models::constants::mcp::ENV_KEY;
use aidp_agents::models::constants::mcp::SERVERS_KEY;
use aidp_agents::{McpServerConfig, McpTransport, ProviderRunner};
use aidp_gateway_sessions::builtin_providers::layout_of;
use aidp_util::env;
use aidp_util::names::CONFIG_YAML_FILE;
use aidp_util::names::HERMES_APP_DIR as HERMES_DIR;
use aidp_util::names::SKILLS_DIR;
use aidp_util::paths::path_key;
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
            .extend(strings(document, "enabledMcpjsonServers").map(str::to_string));
        self.disabled
            .extend(strings(document, "disabledMcpjsonServers").map(str::to_string));
        self.enable_all |= document
            .and_then(|d| d.get("enableAllProjectMcpServers"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if let Some(variables) = object(document, ENV_KEY) {
            self.variables.extend(variables.keys().cloned());
        }
    }

    fn read(sources: &AgentToolsSources, user: Option<&Value>, home: &[Value]) -> Self {
        let mut settings = Self::default();
        let directories: BTreeSet<&Path> =
            project_directories(sources).chain(sources.home).collect();
        for directory in directories {
            settings.absorb(claude_project(user, directory));
            if sources.home == Some(directory) {
                continue;
            }
            for file in CLAUDE_SETTINGS_FILES {
                settings.absorb(read_json(&directory.join(CLAUDE_DIR).join(file)).as_ref());
            }
        }
        home.iter()
            .for_each(|document| settings.absorb(Some(document)));
        settings
    }

    /// The approvals written in the user's own files: a repository cannot approve its servers.
    fn read_user(sources: &AgentToolsSources, user: Option<&Value>, home: &[Value]) -> Self {
        let mut settings = Self::default();
        for directory in project_directories(sources) {
            settings.absorb(claude_project(user, directory));
        }
        home.iter()
            .for_each(|document| settings.absorb(Some(document)));
        settings
    }

    fn rejection(&self, name: &str) -> Option<String> {
        if self.disabled.contains(name) {
            Some("Refusé dans Claude".to_string())
        } else if self.enable_all || self.enabled.contains(name) {
            None
        } else {
            Some(PENDING_APPROVAL.to_string())
        }
    }
}

/// The settings files of the home directory, read once for both sets of approvals.
fn home_documents(sources: &AgentToolsSources) -> Vec<Value> {
    sources
        .home
        .into_iter()
        .flat_map(|home| {
            CLAUDE_SETTINGS_FILES
                .into_iter()
                .filter_map(move |file| read_json(&home.join(CLAUDE_DIR).join(file)))
        })
        .collect()
}

/// Every server of the `.mcp.json` files, the nearest directory first.
fn mcp_file_servers(sources: &AgentToolsSources) -> Vec<(String, Value)> {
    project_directories(sources)
        .filter_map(|directory| read_json(&directory.join(MCP_FILE)))
        .flat_map(|project| {
            object(Some(&project), SERVERS_KEY)
                .cloned()
                .unwrap_or_default()
        })
        .collect()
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
    let transport = mcp_entry::transport(entry);
    if transport == McpTransport::Http {
        let url = mcp_entry::url(entry).and_then(Value::as_str);
        return (transport, shown_url(url.unwrap_or_default()));
    }
    let words = entry
        .get(COMMAND_KEY)
        .and_then(Value::as_str)
        .into_iter()
        .chain(strings(Some(entry), ARGS_KEY));
    (transport, shown_command(words))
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
            for (name, fallback) in env::references(text) {
                let identifier =
                    !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
                if fallback.is_none() && identifier {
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

fn add_servers(
    merged: &mut Merged,
    sources: &AgentToolsSources,
    agent: AgentKind,
    servers: Option<&Map<String, Value>>,
    variables: &BTreeSet<String>,
) {
    for (name, entry) in servers.into_iter().flatten() {
        if !mcp_entry::is_off(entry) {
            let reason = missing_variables(sources, entry, variables);
            merged.add(agent, name, entry, reason);
        }
    }
}

fn claude_servers(merged: &mut Merged, sources: &AgentToolsSources) {
    let user = sources
        .home
        .and_then(|home| read_json(&home.join(CLAUDE_HOME_JSON)));
    let settings = ClaudeSettings::read(sources, user.as_ref(), &home_documents(sources));
    let agent = AgentKind::Claude;
    let local = claude_project(user.as_ref(), sources.cwd);
    add_servers(
        merged,
        sources,
        agent,
        object(local, SERVERS_KEY),
        &settings.variables,
    );
    for (name, entry) in mcp_file_servers(sources) {
        let reason = settings
            .rejection(&name)
            .or_else(|| missing_variables(sources, &entry, &settings.variables));
        merged.add(agent, &name, &entry, reason);
    }
    add_servers(
        merged,
        sources,
        agent,
        object(user.as_ref(), SERVERS_KEY),
        &settings.variables,
    );
}

/// The servers a Claude session of `sources.cwd` gets beyond the user ones: its local scope,
/// then the approved entries of the `.mcp.json` files.
pub(crate) fn approved_claude_servers(sources: &AgentToolsSources) -> Vec<(String, Value)> {
    let user = sources
        .home
        .and_then(|home| read_json(&home.join(CLAUDE_HOME_JSON)));
    let home = home_documents(sources);
    let refusals = ClaudeSettings::read(sources, user.as_ref(), &home).disabled;
    let approvals = ClaudeSettings::read_user(sources, user.as_ref(), &home);
    let mut approved: Vec<(String, Value)> = Vec::new();
    for (name, entry) in object(claude_project(user.as_ref(), sources.cwd), SERVERS_KEY)
        .into_iter()
        .flatten()
    {
        approved.push((name.clone(), entry.clone()));
    }
    approved.extend(
        mcp_file_servers(sources)
            .into_iter()
            .filter(|(name, _)| !refusals.contains(name) && approvals.rejection(name).is_none()),
    );
    approved
}

fn dotenv_names(path: &Path) -> BTreeSet<String> {
    env::parse_dotenv(&read_config(path).unwrap_or_default())
        .into_keys()
        .collect()
}

fn mcp_servers(sources: &AgentToolsSources) -> Vec<AgentMcpServer> {
    let mut merged = Merged::default();
    claude_servers(&mut merged, sources);
    let hermes = sources.local_app_data.map(|local| local.join(HERMES_DIR));
    if let Some(hermes) = &hermes {
        let layout = layout_of(ProviderRunner::Hermes);
        let config = layout
            .mcp_config
            .and_then(|file| file.resolve(None, sources.local_app_data))
            .and_then(|file| read_yaml(&file));
        add_servers(
            &mut merged,
            sources,
            AgentKind::Hermes,
            object(config.as_ref(), KEY_MCP_SERVERS_YAML),
            &dotenv_names(&hermes.join(HERMES_ENV_FILE)),
        );
    }
    let antigravity = layout_of(ProviderRunner::Antigravity);
    if let Some(path) = antigravity
        .mcp_config
        .and_then(|file| file.resolve(sources.home, None))
    {
        let config = read_json(&path);
        add_servers(
            &mut merged,
            sources,
            AgentKind::Agy,
            object(config.as_ref(), SERVERS_KEY),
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
                .and_then(|c| c.get(&server.name)?.get("tools")?.as_array())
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

fn expand_directory(sources: &AgentToolsSources, raw: &str) -> Option<PathBuf> {
    match raw.strip_prefix(HOME_PREFIX) {
        Some(rest) => Some(sources.home?.join(rest.trim_start_matches(['/', '\\']))),
        None => Some(PathBuf::from(raw)),
    }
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
        roots.extend(
            layout_of(ProviderRunner::Hermes)
                .skill_roots
                .iter()
                .filter_map(|root| root.resolve(None, Some(local)))
                .map(|root| (AgentKind::Hermes, root)),
        );
        let config = read_yaml(&hermes.join(CONFIG_YAML_FILE));
        let section = config.as_ref().and_then(|c| c.get(KEY_SKILLS));
        hidden_from_hermes.extend(strings(section, KEY_DISABLED).map(str::to_string));
        roots.extend(
            strings(section, "external_dirs")
                .filter_map(|raw| expand_directory(sources, raw))
                .map(|directory| (AgentKind::Hermes, directory)),
        );
    }
    roots.extend(
        layout_of(ProviderRunner::Antigravity)
            .skill_roots
            .iter()
            .filter_map(|root| root.resolve(sources.home, None))
            .map(|root| (AgentKind::Agy, root)),
    );
    let mut merged: BTreeMap<String, (Option<String>, BTreeSet<AgentKind>)> = BTreeMap::new();
    for (agent, root) in roots {
        for path in skill_discovery::manifests(&root, MAX_SKILL_DEPTH) {
            let Some((name, description)) = skill_discovery::describe(&path) else {
                continue;
            };
            if agent == AgentKind::Hermes && hidden_from_hermes.contains(&name) {
                continue;
            }
            let slot = merged.entry(name).or_default();
            if slot.0.is_none() {
                slot.0 = description;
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
