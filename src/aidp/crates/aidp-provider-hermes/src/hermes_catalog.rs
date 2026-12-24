//! The Hermes model catalog read from `hermes acp` (`session/new` `configOptions`), cached.
//!
//! Any failure (no binary, timeout, bad reply) yields `None`: callers fall back to `config.yaml`.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use aidp_core::process_runner::spawn_owned;
use serde::Serialize;
use serde_json::Value;

use crate::models::constants::hermes_acp::{
    ACP_COMMAND, CATALOG_PROBE_TIMEOUT, CATALOG_REFRESH_TIMEOUT, CATALOG_TTL, CLIENT_NAME,
    CLIENT_VERSION, CONFIG_EFFORT, KEY_CONFIG_OPTIONS, KEY_CURRENT_VALUE, KEY_ID, KEY_NAME,
    KEY_OPTIONS, KEY_RESULT, KEY_VALUE, METHOD_INITIALIZE, METHOD_SESSION_NEW, MODELS_CACHE_FILE,
    MODEL_OPTION_ID, PROBE_INITIALIZE_ID, PROBE_SESSION_ID, PROTOCOL_VERSION,
};
use crate::models::{
    AcpCatalog, AcpClientCapabilities, AcpClientInfo, AcpElicitationCapabilities,
    AcpFormElicitationCapabilities, AcpFsCapabilities, AcpInitializeParams, AcpNewSessionParams,
    AcpRequest,
};

/// What the last probe of `program` returned, and when.
#[derive(Default)]
pub struct CatalogCache {
    entry: Mutex<Option<(PathBuf, Instant, Option<AcpCatalog>)>>,
}

static CACHE: CatalogCache = CatalogCache::new();

impl CatalogCache {
    pub const fn new() -> Self {
        Self {
            entry: Mutex::new(None),
        }
    }

    /// The cached catalog of `program` while fresh, else `probe()` stored (failures included).
    pub fn get_or_probe(
        &self,
        program: &Path,
        ttl: Duration,
        probe: impl FnOnce() -> Option<AcpCatalog>,
    ) -> Option<AcpCatalog> {
        let mut slot = self.entry.lock().unwrap_or_else(|error| error.into_inner());
        if let Some((cached, at, catalog)) = slot.as_ref() {
            if cached == program && at.elapsed() < ttl {
                return catalog.clone();
            }
        }
        let catalog = probe();
        *slot = Some((program.to_path_buf(), Instant::now(), catalog.clone()));
        catalog
    }

    /// Replaces the catalog of `program` by a new `probe()`, unless it fails; true when it was replaced.
    pub fn refresh(&self, program: &Path, probe: impl FnOnce() -> Option<AcpCatalog>) -> bool {
        let Some(catalog) = probe() else {
            return false;
        };
        let mut slot = self.entry.lock().unwrap_or_else(|error| error.into_inner());
        *slot = Some((program.to_path_buf(), Instant::now(), Some(catalog)));
        true
    }
}

fn option_of<'a>(options: &'a Value, id: &str) -> Option<&'a Value> {
    options
        .as_array()?
        .iter()
        .find(|option| option[KEY_ID] == id)
}

fn values_of(option: &Value) -> impl Iterator<Item = &Value> {
    option[KEY_OPTIONS].as_array().into_iter().flatten()
}

/// The models and reasoning levels of a `configOptions` array; `None` when it lists no model.
pub fn parse_acp_config_options(config_options: &Value) -> Option<AcpCatalog> {
    let mut catalog = AcpCatalog::default();
    for item in values_of(option_of(config_options, MODEL_OPTION_ID)?) {
        let Some(value) = item[KEY_VALUE].as_str().filter(|value| !value.is_empty()) else {
            continue;
        };
        let label = item[KEY_NAME].as_str().filter(|name| !name.is_empty());
        let entry = (value.to_string(), label.unwrap_or(value).to_string());
        if !catalog.models.iter().any(|(known, _)| known == value) {
            catalog.models.push(entry);
        }
    }
    if catalog.models.is_empty() {
        return None;
    }
    if let Some(effort) = option_of(config_options, CONFIG_EFFORT) {
        catalog.efforts = values_of(effort)
            .filter_map(|item| item[KEY_VALUE].as_str().map(str::to_string))
            .collect();
        catalog.default_effort = effort[KEY_CURRENT_VALUE]
            .as_str()
            .filter(|current| catalog.efforts.iter().any(|known| known == current))
            .map(str::to_string);
    }
    Some(catalog)
}

fn request_line<P: Serialize>(id: u64, method: &'static str, params: P) -> Option<String> {
    serde_json::to_string(&AcpRequest::new(id, method, params)).ok()
}

fn requests() -> Option<String> {
    let initialize = AcpInitializeParams {
        protocol_version: PROTOCOL_VERSION,
        client_capabilities: AcpClientCapabilities {
            fs: AcpFsCapabilities {
                read_text_file: false,
                write_text_file: false,
            },
            terminal: false,
            elicitation: AcpElicitationCapabilities {
                form: AcpFormElicitationCapabilities {},
            },
        },
        client_info: AcpClientInfo {
            name: CLIENT_NAME,
            version: CLIENT_VERSION,
        },
    };
    let cwd = std::env::current_dir().ok()?.to_string_lossy().into_owned();
    let session = AcpNewSessionParams {
        cwd,
        mcp_servers: Vec::new(),
    };
    Some(format!(
        "{}\n{}\n",
        request_line(PROBE_INITIALIZE_ID, METHOD_INITIALIZE, initialize)?,
        request_line(PROBE_SESSION_ID, METHOD_SESSION_NEW, session)?
    ))
}

/// Runs `program acp` with `env`, asks for a session and returns its catalog; the child is killed.
pub fn probe_acp(
    program: &Path,
    env: &[(String, String)],
    timeout: Duration,
) -> Option<AcpCatalog> {
    let input = requests()?;
    let mut command = Command::new(program);
    command
        .arg(ACP_COMMAND)
        .envs(env.iter().map(|(key, value)| (key, value)))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = spawn_owned(&mut command).ok()?;
    let mut stdin = child.take_stdin()?;
    let stdout = child.take_stdout()?;
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if sender.send(line).is_err() {
                break;
            }
        }
    });
    let mut catalog = None;
    if stdin.write_all(input.as_bytes()).is_ok() && stdin.flush().is_ok() {
        let deadline = Instant::now() + timeout;
        while let Ok(line) =
            receiver.recv_timeout(deadline.saturating_duration_since(Instant::now()))
        {
            let Ok(reply) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            if reply[KEY_ID] == PROBE_SESSION_ID {
                catalog = parse_acp_config_options(&reply[KEY_RESULT][KEY_CONFIG_OPTIONS]);
                break;
            }
        }
    }
    drop(stdin);
    let _ = child.kill_tree();
    let _ = child.wait();
    catalog
}

/// The cached ACP catalog of `program`, probed at most once per [`CATALOG_TTL`]. Never probes in
/// unit tests.
pub fn acp_catalog(program: &Path, env: &[(String, String)]) -> Option<AcpCatalog> {
    if cfg!(test) {
        return None;
    }
    CACHE.get_or_probe(program, CATALOG_TTL, || {
        probe_acp(program, env, CATALOG_PROBE_TIMEOUT)
    })
}

/// Probes `program` again after dropping the lists Hermes keeps under `home`; false when it fails.
pub fn refresh_acp_catalog(program: &Path, env: &[(String, String)], home: Option<&Path>) -> bool {
    if cfg!(test) {
        return false;
    }
    if let Some(home) = home {
        let _ = std::fs::remove_file(home.join(MODELS_CACHE_FILE));
    }
    CACHE.refresh(program, || probe_acp(program, env, CATALOG_REFRESH_TIMEOUT))
}

#[cfg(test)]
#[path = "../tests/unit/hermes_catalog_tests.rs"]
mod tests;
