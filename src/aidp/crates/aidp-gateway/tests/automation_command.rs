//! A command automation runs through the process runner port: exit codes, output, env, no templating.

use aidp_core::process_runner::{ProcessRunner, ProcessSpec, SpawnedChild};
use aidp_gateway::automation_command::install_runner;
use aidp_gateway::automations::AutomationEngine;
use aidp_gateway::bus::Bus;
use aidp_gateway::models::constants::automation_command::{
    exit_code_error, timeout_error, OUTPUT_TAIL_CHARS,
};
use aidp_gateway::projects::Projects;
use aidp_gateway::sessions::SessionManager;
use aidp_gateway::shutdown::Shutdown;
use aidp_testkit::{FakeGit, TempWorkspace};
use serde_json::{json, Value};
use std::io::{Cursor, Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const STATUS_DONE: &str = "done";
const STATUS_FAILED: &str = "failed";
const TEMPLATE_ARG: &str = "{{automation.id}}";
const REASON: &str = "test";
const TIMEOUT_SECONDS: u64 = 1;
const EXIT_CODE: i32 = 3;
const EVENT_TYPE: &str = "custom.ping";
const STATUS_SKIPPED_EVENT: &str = "automation.skipped";
const LAST_LINE: &str = "line500";
const WAIT_STEP: Duration = Duration::from_millis(50);
const WAIT_BOUND: Duration = Duration::from_secs(20);
const SLEEP_BOUND: Duration = Duration::from_secs(4);

struct ScriptedChild {
    stdout: Option<Box<dyn Read + Send>>,
    stderr: Option<Box<dyn Read + Send>>,
    code: i32,
    delay: Duration,
    started: Instant,
    killed: AtomicBool,
}

impl SpawnedChild for ScriptedChild {
    fn take_stdout(&mut self) -> Option<Box<dyn Read + Send>> {
        self.stdout.take()
    }
    fn take_stdin(&mut self) -> Option<Box<dyn Write + Send>> {
        None
    }
    fn take_stderr(&mut self) -> Option<Box<dyn Read + Send>> {
        self.stderr.take()
    }
    fn id(&self) -> Option<u32> {
        None
    }
    fn wait(&mut self) -> std::io::Result<i32> {
        while !self.killed.load(Ordering::SeqCst) && self.started.elapsed() < self.delay {
            std::thread::sleep(Duration::from_millis(10));
        }
        Ok(self.code)
    }
    fn try_wait(&mut self) -> std::io::Result<Option<i32>> {
        if self.killed.load(Ordering::SeqCst) || self.started.elapsed() >= self.delay {
            Ok(Some(self.code))
        } else {
            Ok(None)
        }
    }
    fn kill(&mut self) -> std::io::Result<()> {
        self.killed.store(true, Ordering::SeqCst);
        Ok(())
    }
}

#[derive(Default)]
struct ScriptedCommandRunner {
    stdout: String,
    stderr: String,
    code: i32,
    delay: Duration,
    missing: bool,
    recorded: Mutex<Vec<ProcessSpec>>,
}

impl ProcessRunner for ScriptedCommandRunner {
    fn output(&self, _spec: &ProcessSpec) -> std::io::Result<std::process::Output> {
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "automation command runner only spawns",
        ))
    }
    fn spawn(&self, spec: &ProcessSpec) -> std::io::Result<Box<dyn SpawnedChild>> {
        self.recorded.lock().unwrap().push(spec.clone());
        if self.missing {
            return Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "program not found",
            ));
        }
        Ok(Box::new(ScriptedChild {
            stdout: Some(Box::new(Cursor::new(self.stdout.clone().into_bytes()))),
            stderr: Some(Box::new(Cursor::new(self.stderr.clone().into_bytes()))),
            code: self.code,
            delay: self.delay,
            started: Instant::now(),
            killed: AtomicBool::new(false),
        }))
    }
}

fn engine_with_bus(workspace: &TempWorkspace) -> (Arc<AutomationEngine>, Arc<Bus>) {
    let dir = workspace.path();
    std::fs::create_dir_all(dir).unwrap();
    let bus = Arc::new(Bus::new());
    let projects = Arc::new(Projects::load(dir));
    let sessions = SessionManager::load_with_runner(
        dir,
        bus.clone(),
        projects.clone(),
        Arc::new(FakeGit::new()),
    );
    (
        AutomationEngine::load(dir, sessions, projects, bus.clone()),
        bus,
    )
}

fn engine(workspace: &TempWorkspace) -> Arc<AutomationEngine> {
    engine_with_bus(workspace).0
}

fn wait_until(condition: impl Fn() -> bool) -> bool {
    let started = Instant::now();
    while started.elapsed() < WAIT_BOUND {
        if condition() {
            return true;
        }
        std::thread::sleep(WAIT_STEP);
    }
    false
}

fn command_automation(args: &[&str]) -> Value {
    json!({
        "name": "command",
        "trigger": { "kind": "webhook" },
        "action": { "kind": "command", "program": "scripted-cmd", "args": args },
    })
}

#[test]
fn exit_zero_is_done_with_the_output_in_the_note() {
    let _guard = install_runner(Arc::new(ScriptedCommandRunner {
        stdout: "hello
"
        .to_string(),
        ..Default::default()
    }));
    let workspace = TempWorkspace::new("command-done");
    let engine = engine(&workspace);
    let automation = engine.upsert(command_automation(&["hello"])).unwrap();
    let run = engine
        .run_automation(&automation.id, REASON, json!({}))
        .unwrap();
    assert_eq!(run.status, STATUS_DONE);
    assert!(run.note.unwrap().contains("hello"));
    assert!(run.ended_at.is_some());
}

#[test]
fn non_zero_exit_is_failed_with_the_code() {
    let _guard = install_runner(Arc::new(ScriptedCommandRunner {
        code: EXIT_CODE,
        ..Default::default()
    }));
    let workspace = TempWorkspace::new("command-failed");
    let engine = engine(&workspace);
    let automation = engine.upsert(command_automation(&["fail"])).unwrap();
    let run = engine
        .run_automation(&automation.id, REASON, json!({}))
        .unwrap();
    assert_eq!(run.status, STATUS_FAILED);
    assert_eq!(
        run.error.as_deref(),
        Some(exit_code_error(EXIT_CODE).as_str())
    );
}

#[test]
fn a_missing_program_is_failed() {
    let _guard = install_runner(Arc::new(ScriptedCommandRunner {
        missing: true,
        ..Default::default()
    }));
    let workspace = TempWorkspace::new("command-missing");
    let engine = engine(&workspace);
    let automation = engine
        .upsert(json!({
            "name": "missing",
            "trigger": { "kind": "webhook" },
            "action": { "kind": "command", "program": "aidp-no-such-program" },
        }))
        .unwrap();
    let run = engine
        .run_automation(&automation.id, REASON, json!({}))
        .unwrap();
    assert_eq!(run.status, STATUS_FAILED);
    assert!(run.error.is_some());
}

#[test]
fn arguments_are_not_rendered_and_the_context_is_exported() {
    let runner = Arc::new(ScriptedCommandRunner::default());
    let _guard = install_runner(runner.clone());
    let workspace = TempWorkspace::new("command-env");
    let engine = engine(&workspace);
    let automation = engine.upsert(command_automation(&[TEMPLATE_ARG])).unwrap();
    let run = engine
        .run_automation(&automation.id, REASON, json!({ "payload": "injected" }))
        .unwrap();
    assert_eq!(run.status, STATUS_DONE);
    let recorded = runner.recorded.lock().unwrap();
    let spec = &recorded[0];
    assert_eq!(spec.args, [TEMPLATE_ARG]);
    assert_eq!(
        spec.envs.get("AIDP_AUTOMATION_ID").map(String::as_str),
        Some(automation.id.as_str())
    );
    assert_eq!(
        spec.envs.get("AIDP_AUTOMATION_RUN_ID").map(String::as_str),
        Some(run.id.as_str())
    );
    assert!(
        spec.envs
            .get("AIDP_AUTOMATION_CONTEXT")
            .is_some_and(|v| v.contains("injected")),
        "{:?}",
        spec.envs
    );
}

#[test]
fn a_command_over_its_timeout_is_failed_and_returns_promptly() {
    let _guard = install_runner(Arc::new(ScriptedCommandRunner {
        delay: Duration::from_secs(7),
        ..Default::default()
    }));
    let workspace = TempWorkspace::new("command-timeout");
    let engine = engine(&workspace);
    let automation = engine
        .upsert(json!({
            "name": "slow",
            "trigger": { "kind": "webhook" },
            "action": {
                "kind": "command",
                "program": "scripted-cmd",
                "args": ["slow"],
                "timeoutSeconds": TIMEOUT_SECONDS,
            },
        }))
        .unwrap();
    let started = Instant::now();
    let run = engine
        .run_automation(&automation.id, REASON, json!({}))
        .unwrap();
    assert!(started.elapsed() < SLEEP_BOUND, "{:?}", started.elapsed());
    assert_eq!(run.status, STATUS_FAILED);
    assert_eq!(
        run.error.as_deref(),
        Some(timeout_error(TIMEOUT_SECONDS).as_str())
    );
}

#[test]
fn long_output_keeps_only_the_end_in_the_note() {
    let lines: String = (1..=500)
        .map(|i| {
            format!(
                "line{i}
"
            )
        })
        .collect();
    let _guard = install_runner(Arc::new(ScriptedCommandRunner {
        stdout: lines,
        ..Default::default()
    }));
    let workspace = TempWorkspace::new("command-long-output");
    let engine = engine(&workspace);
    let automation = engine.upsert(command_automation(&["lines"])).unwrap();
    let run = engine
        .run_automation(&automation.id, REASON, json!({}))
        .unwrap();
    assert_eq!(run.status, STATUS_DONE);
    let note = run.note.unwrap();
    assert_eq!(note.chars().count(), OUTPUT_TAIL_CHARS);
    assert!(note.ends_with(LAST_LINE), "{note}");
}

#[test]
fn an_event_command_does_not_block_the_bus_and_skips_a_second_run_in_flight() {
    let _guard = install_runner(Arc::new(ScriptedCommandRunner {
        delay: Duration::from_secs(3),
        ..Default::default()
    }));
    let workspace = TempWorkspace::new("command-event");
    let (engine, bus) = engine_with_bus(&workspace);
    let shutdown = Arc::new(Shutdown::new());
    engine.start_threads(shutdown.clone());
    let automation = engine
        .upsert(json!({
            "name": "on-event",
            "enabled": true,
            "trigger": { "kind": "event", "on": [EVENT_TYPE] },
            "action": {
                "kind": "command",
                "program": "scripted-cmd",
                "args": ["slow"],
            },
        }))
        .unwrap();
    bus.emit(EVENT_TYPE, json!({}));
    bus.emit(EVENT_TYPE, json!({}));
    let started = Instant::now();
    let skipped = wait_until(|| {
        bus.recent(1_000, 0)
            .iter()
            .any(|event| event["type"] == STATUS_SKIPPED_EVENT)
    });
    assert!(skipped);
    assert!(started.elapsed() < SLEEP_BOUND, "{:?}", started.elapsed());
    assert!(wait_until(|| {
        engine
            .list_runs(Some(&automation.id), 10)
            .iter()
            .any(|run| run.status == STATUS_DONE)
    }));
    assert_eq!(engine.list_runs(Some(&automation.id), 10).len(), 1);
    shutdown.set();
}
