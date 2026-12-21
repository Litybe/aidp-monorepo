//! The spawn, run, fail and stop lifecycle of the remote-control servers against fake programs.

use super::*;
use std::process::Command;
use std::time::{Duration, Instant};

const URL: &str = "https://claude.ai/code/session_abc";
const WAIT: Duration = Duration::from_secs(10);

#[cfg(windows)]
mod shell {
    pub const PROGRAM: &str = "cmd";
    pub const FLAG: &str = "/C";
    pub const PAUSE: &str = "ping -n 31 127.0.0.1 >nul";
    pub const FAIL: &str = "echo boom 1>&2 & exit 3";
    pub const AND: &str = " & ";
}

#[cfg(not(windows))]
mod shell {
    pub const PROGRAM: &str = "sh";
    pub const FLAG: &str = "-c";
    pub const PAUSE: &str = "sleep 30";
    pub const FAIL: &str = "echo boom >&2; exit 3";
    pub const AND: &str = "; ";
}

fn project() -> Project {
    Project {
        id: "p1".into(),
        name: "game".into(),
        path: ".".into(),
        runs_count: 0,
        test_checkout: None,
    }
}

struct ScriptProvider {
    program: &'static str,
    script: &'static str,
}

impl AgentProvider for ScriptProvider {
    fn id(&self) -> &str {
        "script"
    }

    fn capabilities(&self) -> aidp_agents::Capabilities {
        aidp_agents::Capabilities::default()
    }

    fn remote_control_command(&self, _name: &str, _work_dir: &str) -> Result<Command, AgentError> {
        let mut command = Command::new(self.program);
        command.args([shell::FLAG, self.script]);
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

fn manager_running(program: &'static str, script: &'static str) -> Manager {
    Manager {
        sessions: RemoteSessions::default(),
        provider: Arc::new(ScriptProvider { program, script }),
    }
}

fn manager(script: &'static str) -> Manager {
    manager_running(shell::PROGRAM, script)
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
fn url_flips_starting_to_running_then_stop_removes_it() {
    let manager = manager(Box::leak(
        format!("echo {URL}{}{}", shell::AND, shell::PAUSE).into_boxed_str(),
    ));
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
    let exited = manager("echo hi");
    exited.start(Some("custom"));
    let done = wait_for(&exited, |s| s.status == RemoteSessionStatus::Exited);
    assert_eq!(done.name, "custom");
    assert!(done.ended_at.is_some());

    let failed = manager(shell::FAIL);
    failed.start(None);
    let done = wait_for(&failed, |s| s.status == RemoteSessionStatus::Failed);
    assert_eq!(done.error.as_deref(), Some("boom"));
}

#[test]
fn spawn_error_is_a_failed_session() {
    let manager = manager_running("/nonexistent/claude", "");
    let session = manager.start(None);
    assert_eq!(session.status, RemoteSessionStatus::Failed);
    assert!(session
        .error
        .expect("error")
        .starts_with(SPAWN_ERROR_PREFIX));
    assert_eq!(manager.list().len(), 1);
}

#[test]
fn list_is_newest_first() {
    let manager = manager(shell::PAUSE);
    let first = manager.start(None);
    let second = manager.start(None);
    let ids: Vec<String> = manager.list().into_iter().map(|s| s.id).collect();
    assert_eq!(ids, vec![second.id, first.id]);
    manager.stop_all();
}

#[test]
fn it_production_spawns_claude_remote_control_with_the_name() {
    let workspace = aidp_testkit::TempWorkspace::new("remote-production");
    let shim = aidp_testkit::ProcShim::new("claude", &workspace);
    shim.set_stdout(&format!("{URL}\n"));
    let _env = aidp_testkit::EnvGuard::unset("AIDP_CLAUDE_BIN");
    let provider = crate::builtin_providers::builtin_providers(
        crate::builtin_providers::production_runner(),
        &aidp_agents::ProvidersConfig::default(),
    )["claude"]
        .clone();
    let manager = RemoteSessions::default();
    manager.start(&provider, &project(), Some("named"));
    let done = wait_for(&manager, |s| s.status == RemoteSessionStatus::Exited);
    assert_eq!(done.url.as_deref(), Some(URL));
    assert_eq!(done.name, "named");
    assert_eq!(shim.argv(), ["remote-control", "--name", "named"]);
}
