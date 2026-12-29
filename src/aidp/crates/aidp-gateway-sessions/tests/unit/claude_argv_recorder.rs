//! Records the command line a launched session hands its process runner.

use std::collections::BTreeMap;
use std::io::{Cursor, Read, Write};
use std::path::Path;
use std::sync::{Arc, Mutex};

use crate::bus::Bus;
use crate::projects::Projects;
use crate::sessions::{Launch, SessionManager, StartRequest};
use aidp_core::process_runner::{ProcessRunner, ProcessSpec, SpawnedChild};
use aidp_testkit::{EnvGuard, TempWorkspace};
use serde::{Deserialize, Serialize};

pub(super) const UPDATE_ENV: &str = "UPDATE_GOLDEN";
pub(super) const AIDP_BIN_KEY: &str = "AIDP_BIN";
pub(super) const PATH_KEY: &str = "PATH";
pub(super) const AIDP_BIN_PLACEHOLDER: &str = "<aidp-bin>";
pub(super) const PATH_PLACEHOLDER: &str = "<path>";
pub(super) const PROJECT_DIR_NAME: &str = "project";
pub(super) const PROJECT_PLACEHOLDER: &str = "<project>";
pub(super) const ENGINE_PROMPT: &str = "prompt";
pub(super) const MCP_VALUE_PREFIX: &str = "AIDP_MCP_VALUE_";
pub(super) const SESSION_FLAG: &str = "--session";
pub(super) const SESSION_PLACEHOLDER: &str = "<session>";
pub(super) const AUTONOMOUS_ENV: &str = "AIDP_AUTONOMOUS";
pub(super) const ALLOWED_PUSH_BRANCH_ENV: &str = "AIDP_ALLOWED_PUSH_BRANCH";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(super) struct RecordedLaunch {
    pub(super) program: String,
    pub(super) args: Vec<String>,
    pub(super) cwd: String,
    pub(super) piped_stdin: bool,
    pub(super) piped_stdout: bool,
    pub(super) piped_stderr: bool,
    pub(super) envs: BTreeMap<String, String>,
}

struct EmptyChild {
    stdout: Vec<u8>,
}

impl SpawnedChild for EmptyChild {
    fn take_stdout(&mut self) -> Option<Box<dyn Read + Send>> {
        Some(Box::new(Cursor::new(std::mem::take(&mut self.stdout))))
    }
    fn take_stdin(&mut self) -> Option<Box<dyn Write + Send>> {
        Some(Box::new(std::io::sink()))
    }
    fn id(&self) -> Option<u32> {
        None
    }
    fn wait(&mut self) -> std::io::Result<i32> {
        Ok(0)
    }
    fn try_wait(&mut self) -> std::io::Result<Option<i32>> {
        Ok(Some(0))
    }
    fn kill(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[derive(Default)]
pub(super) struct RecordingRunner {
    pub(super) specs: Mutex<Vec<ProcessSpec>>,
    pub(super) first_stdout: Mutex<Option<String>>,
}

impl ProcessRunner for RecordingRunner {
    fn output(&self, _spec: &ProcessSpec) -> std::io::Result<std::process::Output> {
        Err(std::io::Error::other("output is not used by sessions"))
    }
    fn spawn(&self, spec: &ProcessSpec) -> std::io::Result<Box<dyn SpawnedChild>> {
        self.specs.lock().unwrap().push(spec.clone());
        let stdout = self.first_stdout.lock().unwrap().take().unwrap_or_default();
        Ok(Box::new(EmptyChild {
            stdout: stdout.into_bytes(),
        }))
    }
}

pub(super) fn normalize(spec: &ProcessSpec) -> RecordedLaunch {
    let cwd = spec.cwd.clone().unwrap_or_default();
    let cwd = if cwd.ends_with(PROJECT_DIR_NAME) {
        PROJECT_PLACEHOLDER.to_string()
    } else {
        cwd.to_string_lossy().to_string()
    };
    let current_exe = std::env::current_exe()
        .unwrap()
        .to_string_lossy()
        .to_string();
    let session_key = spec
        .envs
        .iter()
        .find(|(_, value)| value.as_str() == SESSION_FLAG)
        .and_then(|(key, _)| {
            let index: usize = key.strip_prefix(MCP_VALUE_PREFIX)?.parse().ok()?;
            Some(format!("{MCP_VALUE_PREFIX}{}", index + 1))
        });
    let envs = spec
        .envs
        .iter()
        .map(|(key, value)| {
            let value = match key.as_str() {
                AIDP_BIN_KEY => AIDP_BIN_PLACEHOLDER.to_string(),
                PATH_KEY => PATH_PLACEHOLDER.to_string(),
                _ if *value == current_exe => AIDP_BIN_PLACEHOLDER.to_string(),
                _ if Some(key) == session_key.as_ref() => SESSION_PLACEHOLDER.to_string(),
                _ if key.starts_with(MCP_VALUE_PREFIX) && value.ends_with(PROJECT_DIR_NAME) => {
                    PROJECT_PLACEHOLDER.to_string()
                }
                _ => value.clone(),
            };
            (key.clone(), value)
        })
        .collect();
    RecordedLaunch {
        program: spec.program.clone(),
        args: spec.args.clone(),
        cwd,
        piped_stdin: spec.piped_stdin,
        piped_stdout: spec.piped_stdout,
        piped_stderr: spec.piped_stderr,
        envs,
    }
}

pub(super) fn record_launch(
    tag: &str,
    request: impl FnOnce(String) -> StartRequest,
) -> RecordedLaunch {
    let current_exe = std::env::current_exe().unwrap();
    let _env = EnvGuard::set(AIDP_BIN_KEY, current_exe.to_str().unwrap());
    let ws = TempWorkspace::new(tag);
    let state_dir = ws.child("state");
    std::fs::create_dir_all(&state_dir).unwrap();
    let project_dir = ws.child(PROJECT_DIR_NAME);
    std::fs::create_dir_all(&project_dir).unwrap();
    let bus = Arc::new(Bus::new());
    let projects = Arc::new(Projects::load(&state_dir));
    let project = projects.add(project_dir.to_str().unwrap());
    let runner = Arc::new(RecordingRunner::default());
    let manager = SessionManager::load_with_runner(&state_dir, bus, projects, runner.clone());
    match manager.start(request(project.id)).unwrap() {
        Launch::Started(_) => {}
        Launch::Queued(_) => panic!("expected an immediate launch"),
    }
    let specs = runner.specs.lock().unwrap();
    assert_eq!(specs.len(), 1);
    assert_mcp_values_are_not_shared(&specs[0]);
    normalize(&specs[0])
}

/// Each MCP variable is referenced by exactly one value of one `--mcp-config`.
fn assert_mcp_values_are_not_shared(spec: &ProcessSpec) {
    let placeholder = format!("${{{MCP_VALUE_PREFIX}");
    let references: usize = spec
        .args
        .iter()
        .map(|argument| argument.matches(&placeholder).count())
        .sum();
    let variables = spec
        .envs
        .keys()
        .filter(|name| name.starts_with(MCP_VALUE_PREFIX))
        .count();
    assert_eq!(references, variables);
}

pub(super) fn assert_matches_fixture(recorded: &RecordedLaunch, fixture: &str) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(fixture);
    if std::env::var(UPDATE_ENV).is_ok() {
        let text = serde_json::to_string_pretty(recorded).unwrap() + "\n";
        std::fs::write(&path, text).unwrap();
    }
    let expected: RecordedLaunch =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(&expected, recorded);
}

pub(super) fn base_request(project_id: String) -> StartRequest {
    StartRequest {
        project_id,
        ..StartRequest::default()
    }
}

pub(super) fn prompt_request(project_id: String) -> StartRequest {
    StartRequest {
        engine: Some(ENGINE_PROMPT.to_string()),
        prompt: Some("matrix".to_string()),
        ..base_request(project_id)
    }
}
