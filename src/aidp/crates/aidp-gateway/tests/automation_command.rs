//! A command automation runs a real child process: exit codes, output, env, no templating.

use aidp_gateway::automations::AutomationEngine;
use aidp_gateway::bus::Bus;
use aidp_gateway::models::constants::automation_command::{
    exit_code_error, timeout_error, OUTPUT_TAIL_CHARS,
};
use aidp_gateway::projects::Projects;
use aidp_gateway::sessions::SessionManager;
use aidp_gateway::shutdown::Shutdown;
use aidp_testkit::TempWorkspace;
use serde_json::{json, Value};
use std::sync::Arc;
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

#[cfg(windows)]
const SLEEP_SCRIPT: &str = "ping -n 8 127.0.0.1 >NUL";
#[cfg(not(windows))]
const SLEEP_SCRIPT: &str = "sleep 7";

#[cfg(windows)]
const SHORT_SLEEP_SCRIPT: &str = "ping -n 4 127.0.0.1 >NUL";
#[cfg(not(windows))]
const SHORT_SLEEP_SCRIPT: &str = "sleep 3";

#[cfg(windows)]
const MANY_LINES_SCRIPT: &str = "for /L %i in (1,1,500) do @echo line%i";
#[cfg(not(windows))]
const MANY_LINES_SCRIPT: &str = "i=1; while [ $i -le 500 ]; do echo line$i; i=$((i+1)); done";

#[cfg(windows)]
const SHELL: (&str, &str) = ("cmd", "/C");
#[cfg(not(windows))]
const SHELL: (&str, &str) = ("sh", "-c");

#[cfg(windows)]
const ENV_REFERENCE: &str =
    "%AIDP_AUTOMATION_ID% %AIDP_AUTOMATION_RUN_ID% %AIDP_AUTOMATION_CONTEXT%";
#[cfg(not(windows))]
const ENV_REFERENCE: &str = "$AIDP_AUTOMATION_ID $AIDP_AUTOMATION_RUN_ID $AIDP_AUTOMATION_CONTEXT";

fn engine_with_bus(workspace: &TempWorkspace) -> (Arc<AutomationEngine>, Arc<Bus>) {
    let dir = workspace.path();
    std::fs::create_dir_all(dir).unwrap();
    let bus = Arc::new(Bus::new());
    let projects = Arc::new(Projects::load(dir));
    let sessions = SessionManager::load(dir, bus.clone(), projects.clone());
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

fn shell_automation(script: &str) -> Value {
    json!({
        "name": "command",
        "trigger": { "kind": "webhook" },
        "action": { "kind": "command", "program": SHELL.0, "args": [SHELL.1, script] },
    })
}

#[test]
fn exit_zero_is_done_with_the_output_in_the_note() {
    let workspace = TempWorkspace::new("command-done");
    let engine = engine(&workspace);
    let automation = engine.upsert(shell_automation("echo hello")).unwrap();
    let run = engine
        .run_automation(&automation.id, REASON, json!({}))
        .unwrap();
    assert_eq!(run.status, STATUS_DONE);
    assert!(run.note.unwrap().contains("hello"));
    assert!(run.ended_at.is_some());
}

#[test]
fn non_zero_exit_is_failed_with_the_code() {
    let workspace = TempWorkspace::new("command-failed");
    let engine = engine(&workspace);
    let automation = engine
        .upsert(shell_automation(&format!("exit {EXIT_CODE}")))
        .unwrap();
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
    let workspace = TempWorkspace::new("command-env");
    let engine = engine(&workspace);
    let script = format!("echo {TEMPLATE_ARG} {ENV_REFERENCE}");
    let automation = engine.upsert(shell_automation(&script)).unwrap();
    let run = engine
        .run_automation(&automation.id, REASON, json!({ "payload": "injected" }))
        .unwrap();
    assert_eq!(run.status, STATUS_DONE);
    let note = run.note.unwrap();
    assert!(
        note.contains(&format!("{} {} ", automation.id, run.id)),
        "{note}"
    );
    assert!(note.contains("injected"), "{note}");
    assert!(note.contains(TEMPLATE_ARG), "{note}");
}

#[test]
fn a_command_over_its_timeout_is_failed_and_returns_promptly() {
    let workspace = TempWorkspace::new("command-timeout");
    let engine = engine(&workspace);
    let automation = engine
        .upsert(json!({
            "name": "slow",
            "trigger": { "kind": "webhook" },
            "action": {
                "kind": "command",
                "program": SHELL.0,
                "args": [SHELL.1, SLEEP_SCRIPT],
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
    let workspace = TempWorkspace::new("command-long-output");
    let engine = engine(&workspace);
    let automation = engine.upsert(shell_automation(MANY_LINES_SCRIPT)).unwrap();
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
                "program": SHELL.0,
                "args": [SHELL.1, SHORT_SLEEP_SCRIPT],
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
