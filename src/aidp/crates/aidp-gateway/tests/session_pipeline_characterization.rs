//! Characterization of the session pipeline: recorded Claude streams replayed through a real
//! `SessionManager` must keep producing the same events, bus traffic and final record.

use std::sync::Arc;
use std::time::{Duration, Instant};

use aidp_core::process_runner::{ProcessRunner, ScriptedProcessRunner};
use aidp_gateway::bus::Bus;
use aidp_gateway::models::enums::SessionStatus;
use aidp_gateway::projects::Projects;
use aidp_gateway::sessions::{Launch, SessionManager, StartRequest};
use aidp_testkit::TempWorkspace;
use serde_json::{json, Map, Value};

const EXPECTED: &str = include_str!("fixtures/session_pipeline/expected.json");
const EXPECTED_PATH: &str = "tests/fixtures/session_pipeline/expected.json";
const UPDATE_ENV: &str = "AIDP_UPDATE_GOLDEN";
const SCENARIOS: &[(&str, &str)] = &[
    (
        "claude_session",
        include_str!("fixtures/claude_session.jsonl"),
    ),
    (
        "fake_provider_stream",
        include_str!("fixtures/fake_provider/stream.jsonl"),
    ),
    (
        "ask_user_question",
        include_str!("fixtures/claude_ask_user_question/stream.jsonl"),
    ),
    (
        "ask_user_question_multi",
        include_str!("fixtures/claude_ask_user_question/multi.jsonl"),
    ),
    ("rich", include_str!("fixtures/session_pipeline/rich.jsonl")),
    (
        "failing",
        include_str!("fixtures/session_pipeline/failing.jsonl"),
    ),
    (
        "auth_failure",
        include_str!("fixtures/session_pipeline/auth_failure.jsonl"),
    ),
    (
        "unparsed",
        include_str!("fixtures/session_pipeline/unparsed.jsonl"),
    ),
];
const VOLATILE_KEYS: &[&str] = &[
    "ts",
    "projectId",
    "createdAt",
    "startedAt",
    "endedAt",
    "updatedAt",
    "observedAt",
    "lastCompactedAt",
    "cwd",
    "workspace",
    "projectName",
    "title",
];
const SESSION_PLACEHOLDER: &str = "<SESSION>";
const PROJECT_PLACEHOLDER: &str = "<PROJECT>";
const ENDED_EVENT: &str = "session.ended";
const CHANGES_EVENT: &str = "session.changes";
const EVENT_TYPE_KEY: &str = "type";
const BACKSLASH: char = '\\';
const WAIT: Duration = Duration::from_secs(10);
const POLL: Duration = Duration::from_millis(20);
const SETTLE: Duration = Duration::from_millis(200);

fn start_request(project_id: String) -> StartRequest {
    StartRequest {
        project_id,
        engine: Some("prompt".to_string()),
        prompt: Some("characterize the pipeline".to_string()),
        ..StartRequest::default()
    }
}

fn wait_until(mut done: impl FnMut() -> bool, what: &str) {
    let deadline = Instant::now() + WAIT;
    while !done() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(POLL);
    }
}

fn scrub(value: &Value, session_id: &str, project_dir: &str) -> Value {
    match value {
        Value::Object(map) => Value::Object(
            map.iter()
                .filter(|(key, _)| !VOLATILE_KEYS.contains(&key.as_str()))
                .map(|(key, inner)| (key.clone(), scrub(inner, session_id, project_dir)))
                .collect::<Map<String, Value>>(),
        ),
        Value::Array(items) => Value::Array(
            items
                .iter()
                .map(|inner| scrub(inner, session_id, project_dir))
                .collect(),
        ),
        Value::String(text) => Value::String(
            text.replace(BACKSLASH, "/")
                .replace(session_id, SESSION_PLACEHOLDER)
                .replace(project_dir, PROJECT_PLACEHOLDER),
        ),
        other => other.clone(),
    }
}

fn replay(name: &str, stream: &str) -> Value {
    let _path = aidp_testkit::EnvGuard::set("PATH", "");
    let workspace = TempWorkspace::new(&format!("session_pipeline_{name}"));
    let state_dir = workspace.child("state");
    std::fs::create_dir_all(&state_dir).unwrap();
    let project_dir = workspace.child("project");
    std::fs::create_dir_all(&project_dir).unwrap();
    let bus = Arc::new(Bus::new());
    let projects = Arc::new(Projects::load(&state_dir));
    let project = projects.add(project_dir.to_str().unwrap());
    let runner: Arc<dyn ProcessRunner> =
        Arc::new(ScriptedProcessRunner::new().with_spawn_stdout(stream.as_bytes().to_vec()));
    let manager = SessionManager::load_with_runner(&state_dir, bus.clone(), projects, runner);
    let Launch::Started(started) = manager.start(start_request(project.id)).expect("start") else {
        panic!("expected an immediate launch");
    };
    let session_id = started.id.clone();
    wait_until(
        || {
            manager
                .get(&session_id)
                .is_some_and(|record| record.status != SessionStatus::Running)
        },
        "session to leave running",
    );
    wait_until(
        || {
            bus.recent(1000, 0)
                .iter()
                .any(|event| event[EVENT_TYPE_KEY] == ENDED_EVENT)
        },
        "session.ended event",
    );
    std::thread::sleep(SETTLE);
    let project_text = project_dir.to_string_lossy().replace(BACKSLASH, "/");
    let clean = |value: &Value| scrub(value, &session_id, &project_text);
    let events: Vec<Value> = manager.events(&session_id).iter().map(clean).collect();
    let bus_events: Vec<Value> = bus
        .recent(1000, 0)
        .iter()
        .filter(|event| event[EVENT_TYPE_KEY] != CHANGES_EVENT)
        .map(|event| {
            let mut event = clean(event);
            event.as_object_mut().map(|fields| fields.remove("id"));
            event
        })
        .collect();
    let record = serde_json::to_value(manager.get(&session_id).expect("record")).unwrap();
    json!({ "events": events, "bus": bus_events, "record": clean(&record) })
}

#[test]
fn recorded_claude_streams_keep_their_session_events_bus_traffic_and_record() {
    let actual: Map<String, Value> = SCENARIOS
        .iter()
        .map(|(name, stream)| (name.to_string(), replay(name, stream)))
        .collect();
    let actual = Value::Object(actual);
    if std::env::var(UPDATE_ENV).is_ok() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(EXPECTED_PATH);
        std::fs::write(path, serde_json::to_string_pretty(&actual).unwrap() + "\n").unwrap();
        return;
    }
    let expected: Value = serde_json::from_str(EXPECTED).expect("expected is json");
    assert_eq!(
        serde_json::to_string_pretty(&actual).unwrap(),
        serde_json::to_string_pretty(&expected).unwrap()
    );
}
