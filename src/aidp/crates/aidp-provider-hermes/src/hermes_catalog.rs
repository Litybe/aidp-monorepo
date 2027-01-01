//! The Hermes model catalog read from `hermes acp` (`session/new` `configOptions`), cached.
//!
//! Any failure (no binary, timeout, bad reply) yields `None`: callers fall back to `config.yaml`.

use aidp_agents::models::constants::json_rpc::METHOD_INITIALIZE;
use aidp_util::sync::lock;
use std::collections::BTreeMap;
use std::io::Write;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use aidp_core::process_runner::{for_each_line, spawn_owned};
use serde::Serialize;
use serde_json::Value;

use crate::lenient::read;
use crate::models::acp_config_option::AcpConfigOption;
use crate::models::acp_session_result::AcpSessionResult;
use crate::models::constants::hermes_acp::{
    ACP_COMMAND, CATALOG_PROBE_TIMEOUT, CATALOG_REFRESH_FAILED, CATALOG_REFRESH_TIMEOUT,
    CATALOG_TTL, CONFIG_EFFORT, METHOD_SESSION_NEW, MODELS_CACHE_FILE, MODEL_OPTION_ID,
    PROBE_INITIALIZE_ID, PROBE_SESSION_ID,
};
use crate::models::{
    AcpCatalog, AcpInitializeParams, AcpNewSessionParams, AcpRequest, CatalogSlot,
};

type CatalogKey = (PathBuf, Vec<(String, String)>);

/// How a catalog is read; [`probe_acp`] outside tests.
pub type AcpProbe = fn(&Path, &[(String, String)], Duration) -> Option<AcpCatalog>;

/// The catalog of each program and environment, probed in the background.
#[derive(Default)]
pub struct CatalogCache {
    slots: Mutex<BTreeMap<CatalogKey, CatalogSlot>>,
}

static CACHE: CatalogCache = CatalogCache::new();

impl CatalogCache {
    pub const fn new() -> Self {
        Self {
            slots: Mutex::new(BTreeMap::new()),
        }
    }

    /// The last catalog of `program` run with `env`, never waiting: once older than `ttl`, `probe()`
    /// runs on a thread and its result (failures included) replaces it.
    pub fn get_or_start(
        &'static self,
        program: &Path,
        env: &[(String, String)],
        ttl: Duration,
        probe: impl FnOnce() -> Option<AcpCatalog> + Send + 'static,
    ) -> Option<AcpCatalog> {
        let key = (program.to_path_buf(), env.to_vec());
        let mut slots = lock(&self.slots);
        let slot = slots.entry(key.clone()).or_default();
        let fresh = slot.probed_at.is_some_and(|at| at.elapsed() < ttl);
        if !fresh && !slot.probing {
            slot.probing = true;
            let started = Instant::now();
            std::thread::spawn(move || {
                let catalog = probe();
                let mut slots = lock(&self.slots);
                let slot = slots.entry(key).or_default();
                slot.probing = false;
                match slot.probed_at {
                    Some(at) if at > started => {}
                    _ => {
                        slot.probed_at = Some(Instant::now());
                        slot.catalog = catalog;
                    }
                }
            });
        }
        slot.catalog.clone()
    }

    /// Replaces the catalog of `program` and `env` by a new `probe()`, unless it fails; true when it was replaced.
    pub fn refresh(
        &self,
        program: &Path,
        env: &[(String, String)],
        probe: impl FnOnce() -> Option<AcpCatalog>,
    ) -> bool {
        let Some(catalog) = probe() else {
            return false;
        };
        let mut slots = lock(&self.slots);
        let slot = slots
            .entry((program.to_path_buf(), env.to_vec()))
            .or_default();
        slot.probed_at = Some(Instant::now());
        slot.catalog = Some(catalog);
        true
    }
}

/// The models and reasoning levels of a `configOptions` array; `None` when it lists no model.
pub fn parse_acp_config_options(config_options: &Value) -> Option<AcpCatalog> {
    let mut catalog = AcpCatalog::default();
    for item in AcpConfigOption::find(config_options, MODEL_OPTION_ID)?.values() {
        let Some(value) = item.value.filter(|value| !value.is_empty()) else {
            continue;
        };
        if !catalog.models.iter().any(|(known, _)| *known == value) {
            let label = item.name.filter(|name| !name.is_empty());
            catalog.models.push((value.clone(), label.unwrap_or(value)));
        }
    }
    if catalog.models.is_empty() {
        return None;
    }
    if let Some(effort) = AcpConfigOption::find(config_options, CONFIG_EFFORT) {
        catalog.efforts = effort.values().filter_map(|item| item.value).collect();
        catalog.default_effort = effort
            .current_value
            .filter(|current| catalog.efforts.iter().any(|known| known == current));
    }
    Some(catalog)
}

fn request_line<P: Serialize>(
    id: u64,
    method: &'static str,
    params: P,
) -> serde_json::Result<String> {
    serde_json::to_string(&AcpRequest::new(id, method, params))
}

fn requests() -> std::io::Result<String> {
    let cwd = std::env::current_dir()?.to_string_lossy().into_owned();
    let session = AcpNewSessionParams {
        cwd,
        mcp_servers: Vec::new(),
    };
    Ok(format!(
        "{}\n{}\n",
        request_line(
            PROBE_INITIALIZE_ID,
            METHOD_INITIALIZE,
            AcpInitializeParams::aidp()
        )?,
        request_line(PROBE_SESSION_ID, METHOD_SESSION_NEW, session)?
    ))
}

/// Runs `program acp` with `env`, asks for a session and returns its catalog; the child is killed.
pub fn probe_acp(
    program: &Path,
    env: &[(String, String)],
    timeout: Duration,
) -> Option<AcpCatalog> {
    let input = requests()
        .inspect_err(|error| tracing::warn!(%error, "cannot write the Hermes ACP probe"))
        .ok()?;
    let mut command = Command::new(program);
    command
        .arg(ACP_COMMAND)
        .envs(env.iter().map(|(key, value)| (key, value)))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = spawn_owned(&mut command)
        .inspect_err(|error| tracing::warn!(%error, "cannot run the Hermes ACP probe"))
        .ok()?;
    let mut stdin = child.take_stdin()?;
    let stdout = child.take_stdout()?;
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        for_each_line(stdout, |line| match sender.send(line.to_string()) {
            Ok(()) => ControlFlow::Continue(()),
            Err(_) => ControlFlow::Break(()),
        });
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
            if reply["id"] == PROBE_SESSION_ID {
                let session = read::<AcpSessionResult>(&reply["result"]);
                catalog = parse_acp_config_options(&session.config_options);
                break;
            }
        }
    }
    drop(stdin);
    let _ = child.kill_tree();
    let _ = child.wait();
    catalog
}

/// The cached ACP catalog of `program`, probed in the background at most once per [`CATALOG_TTL`].
pub fn acp_catalog(
    program: &Path,
    env: &[(String, String)],
    probe: AcpProbe,
) -> Option<AcpCatalog> {
    let (owned_program, owned_env) = (program.to_path_buf(), env.to_vec());
    CACHE.get_or_start(program, env, CATALOG_TTL, move || {
        let catalog = probe(&owned_program, &owned_env, CATALOG_PROBE_TIMEOUT);
        if catalog.is_none() {
            tracing::warn!("{CATALOG_REFRESH_FAILED}");
        }
        catalog
    })
}

/// Probes `program` again after dropping the lists Hermes keeps under `home`; false when it fails.
pub fn refresh_acp_catalog(
    program: &Path,
    env: &[(String, String)],
    home: Option<&Path>,
    probe: AcpProbe,
) -> bool {
    if let Some(home) = home {
        match std::fs::remove_file(home.join(MODELS_CACHE_FILE)) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                tracing::warn!(%error, "cannot drop the model lists Hermes cached");
            }
            _ => {}
        }
    }
    CACHE.refresh(program, env, || {
        probe(program, env, CATALOG_REFRESH_TIMEOUT)
    })
}

#[cfg(test)]
#[path = "../tests/unit/hermes_catalog_tests.rs"]
mod tests;
