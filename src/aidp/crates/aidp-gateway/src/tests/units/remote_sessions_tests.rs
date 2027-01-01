//! The spawn, run, fail and stop lifecycle of the remote-control servers against scripted children.

use super::*;
use aidp_core::process_runner::{ProcessRunner, ProcessSpec, SpawnedChild};
use std::io::Cursor;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const URL: &str = "https://claude.ai/code/session_abc";
const WAIT: Duration = Duration::from_secs(10);

fn project() -> Project {
    Project {
        id: "p1".into(),
        name: "game".into(),
        path: ".".into(),
        runs_count: 0,
        test_checkout: None,
    }
}

struct ScriptedChild {
    stdout: Option<Box<dyn Read + Send>>,
    stderr: Option<Box<dyn Read + Send>>,
    hold_open: bool,
    killed: AtomicBool,
    code: i32,
}

impl SpawnedChild for ScriptedChild {
    fn take_stdout(&mut self) -> Option<Box<dyn Read + Send>> {
        self.stdout.take()
    }

    fn take_stdin(&mut self) -> Option<Box<dyn std::io::Write + Send>> {
        None
    }

    fn take_stderr(&mut self) -> Option<Box<dyn Read + Send>> {
        self.stderr.take()
    }

    fn id(&self) -> Option<u32> {
        None
    }

    fn wait(&mut self) -> std::io::Result<i32> {
        while self.hold_open && !self.killed.load(Ordering::SeqCst) {
            thread::sleep(Duration::from_millis(10));
        }
        Ok(self.code)
    }

    fn try_wait(&mut self) -> std::io::Result<Option<i32>> {
        if self.hold_open && !self.killed.load(Ordering::SeqCst) {
            Ok(None)
        } else {
            Ok(Some(self.code))
        }
    }

    fn kill(&mut self) -> std::io::Result<()> {
        self.killed.store(true, Ordering::SeqCst);
        Ok(())
    }
}

#[derive(Default)]
struct ScriptedBehavior {
    stdout: String,
    stderr: String,
    code: i32,
    hold_open: bool,
    spawn_error: Option<&'static str>,
}

struct ScriptedRunner {
    behavior: ScriptedBehavior,
    calls: Mutex<Vec<ProcessSpec>>,
}

impl ScriptedRunner {
    fn new(behavior: ScriptedBehavior) -> Arc<Self> {
        Arc::new(Self {
            behavior,
            calls: Mutex::new(Vec::new()),
        })
    }

    fn calls(&self) -> Vec<ProcessSpec> {
        lock(&self.calls).clone()
    }
}

impl ProcessRunner for ScriptedRunner {
    fn output(&self, _spec: &ProcessSpec) -> std::io::Result<std::process::Output> {
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "remote test runner only spawns",
        ))
    }

    fn spawn(&self, spec: &ProcessSpec) -> std::io::Result<Box<dyn SpawnedChild>> {
        lock(&self.calls).push(spec.clone());
        if let Some(message) = self.behavior.spawn_error {
            return Err(std::io::Error::new(std::io::ErrorKind::NotFound, message));
        }
        Ok(Box::new(ScriptedChild {
            stdout: Some(Box::new(Cursor::new(
                self.behavior.stdout.clone().into_bytes(),
            ))),
            stderr: Some(Box::new(Cursor::new(
                self.behavior.stderr.clone().into_bytes(),
            ))),
            hold_open: self.behavior.hold_open,
            killed: AtomicBool::new(false),
            code: self.behavior.code,
        }))
    }
}

struct ScriptProvider;

impl AgentProvider for ScriptProvider {
    fn id(&self) -> &str {
        "script"
    }

    fn capabilities(&self) -> aidp_agents::Capabilities {
        aidp_agents::Capabilities::default()
    }

    fn remote_control_command(&self, name: &str, _work_dir: &str) -> Result<Command, AgentError> {
        let mut command = Command::new("scripted-agent");
        command
            .args(["--name", name])
            .env("AIDP_KEPT", "kept")
            .env_remove("AIDP_DROPPED");
        Ok(command)
    }

    fn remote_control_url(&self, line: &str) -> Option<String> {
        line.split_whitespace()
            .find(|word| word.starts_with("https://claude.ai"))
            .map(str::to_string)
    }

    fn start(&self, _spec: aidp_agents::AgentSpec) -> Result<aidp_agents::AgentHandle, AgentError> {
        Err(AgentError::UnsupportedControl)
    }
}

struct Manager {
    sessions: RemoteSessions,
    provider: Arc<dyn AgentProvider>,
}

impl Manager {
    fn start(&self, name: Option<&str>) -> RemoteSession {
        self.sessions.start(&self.provider, &project(), name)
    }
}

impl std::ops::Deref for Manager {
    type Target = RemoteSessions;

    fn deref(&self) -> &RemoteSessions {
        &self.sessions
    }
}

fn manager_with(behavior: ScriptedBehavior) -> Manager {
    Manager {
        sessions: RemoteSessions::with_runner(ScriptedRunner::new(behavior)),
        provider: Arc::new(ScriptProvider),
    }
}

fn wait_for(manager: &RemoteSessions, done: impl Fn(&RemoteSession) -> bool) -> RemoteSession {
    let deadline = Instant::now() + WAIT;
    loop {
        if let Some(session) = manager.list().into_iter().find(&done) {
            return session;
        }
        assert!(Instant::now() < deadline, "condition not reached");
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_server_with_its_url_is_polled_far_less_often() {
    assert_eq!(exit_poll_interval(false), Duration::from_millis(15));
    assert_eq!(exit_poll_interval(true), Duration::from_millis(500));
}

#[test]
fn url_flips_starting_to_running_then_stop_removes_it() {
    let manager = manager_with(ScriptedBehavior {
        stdout: format!(
            "{URL}
"
        ),
        hold_open: true,
        ..ScriptedBehavior::default()
    });
    let created = manager.start(None);
    assert_eq!(created.name, "game");
    let running = wait_for(&manager, |s| s.status == RemoteSessionStatus::Running);
    assert_eq!(running.url.as_deref(), Some(URL));
    assert!(manager.stop(&created.id));
    assert!(manager.list().is_empty());
    assert!(!manager.stop(&created.id));
}

#[test]
fn clean_exit_is_exited_and_nonzero_is_failed_with_output() {
    let exited = manager_with(ScriptedBehavior {
        stdout: "hi
"
        .into(),
        ..ScriptedBehavior::default()
    });
    exited.start(Some("custom"));
    let done = wait_for(&exited, |s| s.status == RemoteSessionStatus::Exited);
    assert_eq!(done.name, "custom");
    assert!(done.ended_at.is_some());

    let failed = manager_with(ScriptedBehavior {
        stderr: "boom
"
        .into(),
        code: 3,
        ..ScriptedBehavior::default()
    });
    failed.start(None);
    let done = wait_for(&failed, |s| s.status == RemoteSessionStatus::Failed);
    assert_eq!(done.error.as_deref(), Some("boom"));
}

#[test]
fn spawn_error_is_a_failed_session() {
    let manager = manager_with(ScriptedBehavior {
        spawn_error: Some("not found"),
        ..ScriptedBehavior::default()
    });
    let session = manager.start(None);
    assert_eq!(session.status, RemoteSessionStatus::Failed);
    assert!(session
        .error
        .expect("error")
        .starts_with(SPAWN_ERROR_PREFIX));
    assert_eq!(manager.list().len(), 1);
}

#[test]
fn the_server_gets_the_environment_of_the_provider_and_not_the_input_of_the_daemon() {
    let runner = ScriptedRunner::new(ScriptedBehavior::default());
    let provider: Arc<dyn AgentProvider> = Arc::new(ScriptProvider);
    RemoteSessions::with_runner(runner.clone()).start(&provider, &project(), None);
    let spec = runner.calls().remove(0);
    assert_eq!(spec.envs.get("AIDP_KEPT").map(String::as_str), Some("kept"));
    assert_eq!(spec.env_remove, ["AIDP_DROPPED"]);
    assert!(spec.piped_stdin, "an inherited input would be the daemon's");
}

#[test]
fn list_is_newest_first() {
    let manager = manager_with(ScriptedBehavior {
        hold_open: true,
        ..ScriptedBehavior::default()
    });
    let first = manager.start(None);
    let second = manager.start(None);
    let ids: Vec<String> = manager.list().into_iter().map(|s| s.id).collect();
    assert_eq!(ids, vec![second.id, first.id]);
    manager.stop_all();
}

#[test]
fn it_production_spawns_claude_remote_control_with_the_name() {
    let ws = aidp_testkit::TempWorkspace::new("remote-control");
    let program = ws.child("claude");
    std::fs::write(&program, "").unwrap();
    let program = program.to_string_lossy();
    let _env = aidp_testkit::EnvGuard::with(&[("AIDP_CLAUDE_BIN", Some(program.as_ref()))]);
    let runner = ScriptedRunner::new(ScriptedBehavior {
        stdout: format!(
            "{URL}
"
        ),
        ..ScriptedBehavior::default()
    });
    let provider = crate::builtin_providers::builtin_providers(
        runner.clone(),
        &aidp_agents::ProvidersConfig::default(),
    )["claude"]
        .clone();
    let manager = RemoteSessions::with_runner(runner.clone());
    manager.start(&provider, &project(), Some("named"));
    let done = wait_for(&manager, |s| s.status == RemoteSessionStatus::Exited);
    assert_eq!(done.url.as_deref(), Some(URL));
    assert_eq!(done.name, "named");
    let calls = runner.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].args, ["remote-control", "--name", "named"]);
}
