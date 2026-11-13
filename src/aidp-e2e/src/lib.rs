//! Shared helpers of the e2e suite. Every test runs the `aidp` binary named by `AIDP_BIN` (else
//! the one on `PATH`) against the skill named by `AIDP_SKILL_ROOT` (else the installed one):
//! no mock, no fixture template, nothing compiled from the aidp sources.

use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use tempfile::TempDir;

pub const BIN_ENV: &str = "AIDP_BIN";
pub const SKILL_ROOT_ENV: &str = "AIDP_SKILL_ROOT";
/// Set to `1` to run the live tests, which start real agent sessions.
pub const LIVE_ENV: &str = "AIDP_E2E_LIVE";
pub const LIVE_ON: &str = "1";

const DEFAULT_BIN: &str = "aidp";
const HOME_ENV: &str = "HOME";
const USERPROFILE_ENV: &str = "USERPROFILE";
const VAULT_ENV: &str = "AIDP_VAULT";
const GATEWAY_URL_ENV: &str = "AIDP_GATEWAY_URL";
/// A non-routable gateway: commands that would reach a daemon fail fast instead.
const NO_GATEWAY: &str = "http://127.0.0.1:1";
const DEFAULT_SKILL_DIR: &[&str] = &[".claude", "skills", "ai-dev-pipeline-v7"];
const TEMPLATES_DIR: &str = "templates";
const FLOWS_DIR: &str = "flows";
const YAML_EXTENSION: &str = "yaml";
const INPUTS_FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/template-inputs.json");
const HOME_DIR: &str = "home";
const VAULT_DIR: &str = "vault";
const WORKSPACE_DIR: &str = "workspace";
const KEY_INPUTS: &str = "inputs";
const KEY_DEFAULT: &str = "default";
const KEY_VALUES: &str = "values";
const KEY_KIND: &str = "kind";
const KIND_INTEGER: &str = "integer";
const KIND_NUMBER: &str = "number";
const KIND_BOOL: &str = "bool";
const DUMMY_TEXT: &str = "e2e";

/// The binary under test.
pub fn aidp_bin() -> PathBuf {
    std::env::var_os(BIN_ENV)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(DEFAULT_BIN))
}

fn home() -> PathBuf {
    std::env::var_os(USERPROFILE_ENV)
        .or_else(|| std::env::var_os(HOME_ENV))
        .map(PathBuf::from)
        .unwrap_or_default()
}

/// The real skill under test.
pub fn skill_root() -> PathBuf {
    std::env::var_os(SKILL_ROOT_ENV)
        .map(PathBuf::from)
        .unwrap_or_else(|| DEFAULT_SKILL_DIR.iter().fold(home(), |dir, part| dir.join(part)))
}

/// True when the live tests were asked for.
pub fn live() -> bool {
    std::env::var(LIVE_ENV).as_deref() == Ok(LIVE_ON)
}

fn yaml_files(dir: &Path) -> Vec<(String, PathBuf)> {
    let mut found: Vec<(String, PathBuf)> = std::fs::read_dir(dir)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", dir.display()))
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_file() && path.extension().is_some_and(|ext| ext == YAML_EXTENSION))
        .map(|path| (path.file_stem().unwrap().to_string_lossy().to_string(), path))
        .collect();
    found.sort();
    found
}

/// Every pipeline template of the skill, by id.
pub fn templates() -> Vec<(String, PathBuf)> {
    yaml_files(&skill_root().join(TEMPLATES_DIR))
}

/// Every flow definition of the skill, by id.
pub fn flows() -> Vec<(String, PathBuf)> {
    yaml_files(&skill_root().join(TEMPLATES_DIR).join(FLOWS_DIR))
}

/// A scratch sandbox: its own home and vault, so no test touches the real ones.
pub struct Sandbox {
    dir: TempDir,
}

impl Sandbox {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().expect("temp sandbox");
        for sub in [HOME_DIR, VAULT_DIR, WORKSPACE_DIR] {
            std::fs::create_dir_all(dir.path().join(sub)).unwrap();
        }
        Sandbox { dir }
    }

    /// Working directory of the commands.
    pub fn workspace(&self) -> PathBuf {
        self.dir.path().join(WORKSPACE_DIR)
    }

    /// `aidp` with the real skill, a scratch home and vault, and no reachable daemon.
    pub fn aidp(&self) -> Command {
        let home = self.dir.path().join(HOME_DIR);
        let mut command = Command::new(aidp_bin());
        command
            .current_dir(self.workspace())
            .env(SKILL_ROOT_ENV, skill_root())
            .env(HOME_ENV, &home)
            .env(USERPROFILE_ENV, &home)
            .env(VAULT_ENV, self.dir.path().join(VAULT_DIR))
            .env(GATEWAY_URL_ENV, NO_GATEWAY);
        command
    }
}

impl Default for Sandbox {
    fn default() -> Self {
        Self::new()
    }
}

/// The output of a finished command, as text, for assertion messages.
pub fn describe(output: &Output) -> String {
    format!(
        "exit {:?}\nstdout:\n{}\nstderr:\n{}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn typed_dummy(spec: &serde_yaml::Value) -> Value {
    match spec.get(KEY_KIND).and_then(serde_yaml::Value::as_str) {
        Some(KIND_INTEGER) | Some(KIND_NUMBER) => json!(1),
        Some(KIND_BOOL) => json!(true),
        _ => json!(DUMMY_TEXT),
    }
}

/// Inputs satisfying template `path`: the hand-picked ones of `fixtures/template-inputs.json`,
/// else each declared input's default, first allowed value, or a typed dummy.
pub fn inputs_for(id: &str, path: &Path) -> Value {
    let fixture: Map<String, Value> =
        serde_json::from_str(&std::fs::read_to_string(INPUTS_FIXTURE).unwrap()).unwrap();
    if let Some(inputs) = fixture.get(id) {
        return inputs.clone();
    }
    let template: serde_yaml::Value =
        serde_yaml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let mut inputs = Map::new();
    if let Some(declared) = template.get(KEY_INPUTS).and_then(serde_yaml::Value::as_mapping) {
        for (name, spec) in declared {
            let value = spec
                .get(KEY_DEFAULT)
                .or_else(|| spec.get(KEY_VALUES).and_then(|values| values.as_sequence()?.first()))
                .and_then(|value| serde_json::to_value(value).ok())
                .unwrap_or_else(|| typed_dummy(spec));
            inputs.insert(name.as_str().unwrap_or_default().to_string(), value);
        }
    }
    Value::Object(inputs)
}
