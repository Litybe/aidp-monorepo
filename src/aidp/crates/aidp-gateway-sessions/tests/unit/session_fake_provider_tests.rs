use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use crate::projects::Projects;
use crate::sessions::SessionManager;
use aidp_agents::{
    models::agent_spec::AgentSpec, ProviderEntry, ProvidersConfig, RateWindowSignal, RouteRequest,
};
use aidp_core::process_runner::{ProcessRunner, ScriptedProcessRunner};
use aidp_gateway_base::bus::Bus;
use aidp_gateway_base::models::enums::session_status::SessionStatus;
use aidp_gateway_base::models::{launch::Launch, start_request::StartRequest};
use aidp_provider_claude::models::claude_stream_normalizer::ClaudeStreamNormalizer;
use aidp_testkit::models::fake_script::FakeScript;
use aidp_testkit::temp_workspace::TempWorkspace;
use aidp_testkit::wait::wait_until;
use aidp_tickets::budget::BudgetStats;
use aidp_tickets::config::BudgetConfig;
use serde_json::Value;

const STREAM: &str = include_str!("../fixtures/fake_provider/stream.jsonl");
const FAKE_PROVIDER_ID: &str = "fake";
const UNKNOWN_PROVIDER_ID: &str = "no-such-provider";
const TIER: &str = "opus";
const CONFIGURED_MODEL: &str = "fake-model-9";
const REPLY_FILE: &str = "reply.md";
const SESSION_PLACEHOLDER: &str = "<SESSION>";
const PROJECT_PLACEHOLDER: &str = "<PROJECT>";
const VOLATILE_KEYS: &[&str] = &["id", "ts", "projectId"];
const WAIT: Duration = Duration::from_secs(5);
const BACKSLASH: char = '\\';
const ENDED_EVENT: &str = "session.ended";
const CHANGES_EVENT: &str = "session.changes";

fn start_request(project_id: String) -> StartRequest {
    StartRequest {
        project_id,
        shared_writer_group: None,
        allowed_tools: Vec::new(),
        add_dirs: Vec::new(),
        engine: Some("prompt".to_string()),
        template_id: None,
        target: None,
        inputs: None,
        prompt: Some("hello from the provider test".to_string()),
        permission_mode: None,
        model: None,
        effort: None,
        max_budget_usd: None,
        origin: None,
        automation_id: None,
        automation_run_id: None,
        resume_from: None,
        auto_close: None,
        priority: None,
        context_from: None,
        auto_approve_gates: None,
        inputs_file: None,
        worktree: None,
        workspace: None,
        title: None,
        external: None,
        env: Default::default(),
        provider: None,
        ..StartRequest::default()
    }
}

fn fake_script() -> FakeScript {
    let mut normalizer = ClaudeStreamNormalizer::default();
    let mut script = FakeScript::new();
    for line in STREAM.lines() {
        for event in normalizer.events_for_line(line) {
            script = script.emit(event);
        }
    }
    script.write_file(REPLY_FILE, "Done.").exit_code(0)
}

struct Harness {
    bus: Arc<Bus>,
    manager: Arc<SessionManager>,
    project_id: String,
    project_dir: String,
    _ws: TempWorkspace,
}

fn harness(name: &str, build: impl FnOnce(Arc<SessionManager>) -> Arc<SessionManager>) -> Harness {
    harness_with(name, STREAM, build)
}

fn harness_with(
    name: &str,
    stream: &str,
    build: impl FnOnce(Arc<SessionManager>) -> Arc<SessionManager>,
) -> Harness {
    let ws = TempWorkspace::new(name);
    let state_dir = ws.child("state");
    std::fs::create_dir_all(&state_dir).unwrap();
    let project_dir = ws.child("project");
    std::fs::create_dir_all(&project_dir).unwrap();
    let bus = Arc::new(Bus::new());
    let projects = Arc::new(Projects::load(&state_dir));
    let project = projects.add(project_dir.to_str().unwrap());
    let runner: Arc<dyn ProcessRunner> =
        Arc::new(ScriptedProcessRunner::new().with_spawn_stdout(stream.as_bytes().to_vec()));
    let manager = build(SessionManager::load_with_runner(
        &state_dir,
        bus.clone(),
        projects,
        runner,
    ));
    Harness {
        bus,
        manager,
        project_id: project.id,
        project_dir: project_dir.to_str().unwrap().to_string(),
        _ws: ws,
    }
}

fn scrub(value: &Value, session_id: &str, project_dir: &str) -> Value {
    match value {
        Value::Object(map) => Value::Object(
            map.iter()
                .filter(|(key, _)| !VOLATILE_KEYS.contains(&key.as_str()))
                .map(|(key, inner)| (key.clone(), scrub(inner, session_id, project_dir)))
                .collect(),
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

fn run_session(harness: &Harness) -> (String, Vec<Value>) {
    let (session_id, events, _) = run_session_with_record(harness);
    (session_id, events)
}

fn run_session_with_record(harness: &Harness) -> (String, Vec<Value>, Value) {
    let launch = harness
        .manager
        .start(start_request(harness.project_id.clone()))
        .expect("start must succeed");
    let session_id = match launch {
        Launch::Started(record) => record.id.clone(),
        Launch::Queued(_) => panic!("expected an immediate launch"),
    };
    wait_until("session to end", WAIT, || {
        harness.manager.get(&session_id).is_some_and(|record| {
            !matches!(
                record.status,
                SessionStatus::Running | SessionStatus::WaitingUser
            )
        })
    });
    let status = harness.manager.get(&session_id).unwrap().status;
    assert_eq!(status, SessionStatus::Done);
    let seen = |kind: &str| {
        harness
            .bus
            .recent(1000, 0)
            .iter()
            .any(|event| event["type"] == kind)
    };
    wait_until("session.ended event", WAIT, || seen(ENDED_EVENT));
    wait_until("session.changes event", WAIT, || seen(CHANGES_EVENT));
    let project_dir = harness.project_dir.replace(BACKSLASH, "/");
    let events = harness
        .bus
        .recent(1000, 0)
        .iter()
        .filter(|event| event["type"] != CHANGES_EVENT)
        .map(|event| scrub(event, &session_id, &project_dir))
        .collect();
    let record = serde_json::to_value(harness.manager.get(&session_id).unwrap()).unwrap();
    (session_id, events, record)
}

#[test]
fn fake_provider_session_matches_the_builtin_provider_events() {
    let builtin = harness("session_fake_provider_builtin", |manager| manager);
    let (_, builtin_events) = run_session(&builtin);

    let provider = Arc::new(aidp_testkit::FakeProvider::new(fake_script()));
    let fake = harness("session_fake_provider_fake", |manager| {
        let config = ProvidersConfig {
            default: Some(FAKE_PROVIDER_ID.to_string()),
            ..ProvidersConfig::default()
        };
        manager
            .with_provider(FAKE_PROVIDER_ID, provider.clone())
            .with_providers_config(config)
    });
    let (_, fake_events) = run_session(&fake);

    assert_eq!(provider.launched().len(), 1);
    assert_eq!(fake_events, builtin_events);
    let reply = Path::new(&provider.launched()[0].work_dir).join(REPLY_FILE);
    assert_eq!(std::fs::read_to_string(reply).unwrap(), "Done.");
}

#[test]
fn unknown_provider_fails_launch_naming_the_id() {
    let config = ProvidersConfig {
        default: Some(UNKNOWN_PROVIDER_ID.to_string()),
        ..ProvidersConfig::default()
    };
    let unknown = harness("session_fake_provider_unknown", |manager| {
        manager.with_providers_config(config)
    });
    let error = match unknown
        .manager
        .start(start_request(unknown.project_id.clone()))
    {
        Ok(_) => panic!("launch with an unknown provider must fail"),
        Err(error) => error,
    };
    assert!(
        error.to_string().contains(UNKNOWN_PROVIDER_ID),
        "error was: {error}"
    );
}

/// Config whose `fake` entry maps the `opus` tier to a concrete model.
fn tiered_config(default: Option<&str>) -> ProvidersConfig {
    let mut entry = ProviderEntry::default();
    entry
        .models
        .insert(TIER.to_string(), CONFIGURED_MODEL.to_string());
    let mut config = ProvidersConfig {
        default: default.map(str::to_string),
        ..ProvidersConfig::default()
    };
    config.entries.insert(FAKE_PROVIDER_ID.to_string(), entry);
    config
}

/// A configured tier resolves to the configured model of the default provider.
#[test]
fn configured_tier_maps_to_the_configured_model() {
    let provider = Arc::new(aidp_testkit::FakeProvider::new(fake_script()));
    let tiered = harness("session_provider_tier", |manager| {
        manager
            .with_provider(FAKE_PROVIDER_ID, provider.clone())
            .with_providers_config(tiered_config(Some(FAKE_PROVIDER_ID)))
    });

    let launch = tiered
        .manager
        .resolve_launch_provider(Some(TIER), None, &RouteRequest::default(), None, false)
        .expect("tier resolves");

    assert_eq!(launch.provider.id(), FAKE_PROVIDER_ID);
    assert_eq!(launch.model.as_deref(), Some(CONFIGURED_MODEL));
}

/// The launch override selects the provider although the config default is another one.
#[test]
fn launch_override_selects_the_provider() {
    let provider = Arc::new(aidp_testkit::FakeProvider::new(fake_script()));
    let overridden = harness("session_provider_override", |manager| {
        manager
            .with_provider(FAKE_PROVIDER_ID, provider.clone())
            .with_providers_config(tiered_config(None))
    });

    let launch = overridden
        .manager
        .resolve_launch_provider(
            Some(TIER),
            Some(FAKE_PROVIDER_ID),
            &RouteRequest::default(),
            None,
            false,
        )
        .expect("override resolves");

    assert_eq!(launch.provider.id(), FAKE_PROVIDER_ID);
    assert_eq!(launch.model.as_deref(), Some(CONFIGURED_MODEL));
}

const FALLBACK_PROVIDER_ID: &str = "fallback";
const HOUR_MS: i64 = 3_600_000;

/// The budget ceiling (90 %) is under the routing one (95 %): a provider between the two is held for
/// the autonomous launches only, and a session that resumes stays on its provider.
#[test]
fn a_provider_held_by_the_budget_is_left_by_new_autonomous_launches_only() {
    let mut config = tiered_config(Some(FAKE_PROVIDER_ID));
    config
        .entries
        .insert(FALLBACK_PROVIDER_ID.to_string(), ProviderEntry::default());
    config.routing.default = vec![
        FAKE_PROVIDER_ID.to_string(),
        FALLBACK_PROVIDER_ID.to_string(),
    ];
    let held = harness("session_provider_budget_hold", |manager| {
        manager
            .with_provider(
                FAKE_PROVIDER_ID,
                Arc::new(aidp_testkit::FakeProvider::new(fake_script())),
            )
            .with_provider(
                FALLBACK_PROVIDER_ID,
                Arc::new(
                    aidp_testkit::FakeProvider::new(fake_script()).with_id(FALLBACK_PROVIDER_ID),
                ),
            )
            .with_providers_config(config)
    });
    let now = aidp_gateway_base::time::now_ms();
    held.manager.note_provider_monthly_cap(
        FAKE_PROVIDER_ID,
        Some(RateWindowSignal {
            name: "monthly".to_string(),
            utilization: 0.92,
            resets_at_ms: now + HOUR_MS,
        }),
    );
    let provider_of = |autonomous: bool, resumes: bool| {
        let spec = AgentSpec {
            autonomous,
            ..AgentSpec::default()
        };
        held.manager
            .resolve_launch_provider(None, None, &RouteRequest::default(), Some(&spec), resumes)
            .expect("a provider resolves")
            .provider
            .id()
            .to_string()
    };
    assert_eq!(provider_of(true, false), FAKE_PROVIDER_ID);

    let evaluation = held.manager.evaluate_budget(
        &[],
        &[],
        &BudgetStats::default(),
        &BudgetConfig::default(),
        now,
    );

    assert_eq!(
        evaluation.active_provider.as_deref(),
        Some(FALLBACK_PROVIDER_ID)
    );
    assert_eq!(provider_of(true, false), FALLBACK_PROVIDER_ID);
    assert_eq!(provider_of(true, true), FAKE_PROVIDER_ID);
    assert_eq!(provider_of(false, false), FAKE_PROVIDER_ID);
}

const HOLD: Duration = Duration::from_secs(60);
const PROJECT_COUNT: usize = 3;

/// Puts the previous system settings back when dropped.
struct SettingsGuard(Arc<aidp_core::models::system_settings::SystemSettings>);

impl SettingsGuard {
    fn set_ceiling(max_live_sessions: usize) -> Self {
        let previous = aidp_core::settings::current();
        let mut settings = (*previous).clone();
        settings.gateway.max_live_sessions = max_live_sessions;
        aidp_core::settings::install(settings);
        SettingsGuard(previous)
    }
}

impl Drop for SettingsGuard {
    fn drop(&mut self) {
        aidp_core::settings::install((*self.0).clone());
    }
}

/// A manager whose sessions stay live until cancelled, with one project per workspace.
fn holding_manager(name: &str) -> (Arc<SessionManager>, Vec<String>, TempWorkspace) {
    let ws = TempWorkspace::new(name);
    let state_dir = ws.child("state");
    std::fs::create_dir_all(&state_dir).unwrap();
    let projects = Arc::new(Projects::load(&state_dir));
    let ids = (0..PROJECT_COUNT)
        .map(|index| {
            let dir = ws.child(&format!("project-{index}"));
            std::fs::create_dir_all(&dir).unwrap();
            projects.add(dir.to_str().unwrap()).id
        })
        .collect();
    let provider = Arc::new(aidp_testkit::FakeProvider::new(
        FakeScript::new().delay(HOLD).exit_code(0),
    ));
    let config = ProvidersConfig {
        default: Some(FAKE_PROVIDER_ID.to_string()),
        ..ProvidersConfig::default()
    };
    let runner: Arc<dyn ProcessRunner> = Arc::new(ScriptedProcessRunner::new());
    let manager =
        SessionManager::load_with_runner(&state_dir, Arc::new(Bus::new()), projects, runner)
            .with_provider(FAKE_PROVIDER_ID, provider)
            .with_providers_config(config);
    (manager, ids, ws)
}

fn launch(manager: &Arc<SessionManager>, project_id: &str) -> Launch {
    manager
        .start(start_request(project_id.to_string()))
        .expect("start")
}

fn started_id(launch: Launch) -> String {
    match launch {
        Launch::Started(record) => record.id.clone(),
        Launch::Queued(_) => panic!("expected an immediate launch"),
    }
}

fn running_count(manager: &Arc<SessionManager>) -> usize {
    manager
        .list(Some(SessionStatus::Running), None, 100)
        .iter()
        .filter(|record| record.status == SessionStatus::Running)
        .count()
}

/// Without the new reason the queued launch would carry `workspace-busy`; without the dequeue the
/// queued launch would stay queued after a session ends.
#[test]
fn global_ceiling_queues_with_its_own_reason_and_admits_once_one_ends() {
    let _settings = SettingsGuard::set_ceiling(2);
    let (manager, projects, _ws) = holding_manager("session_global_ceiling");
    let first = started_id(launch(&manager, &projects[0]));
    started_id(launch(&manager, &projects[1]));

    let Launch::Queued(queued) = launch(&manager, &projects[2]) else {
        panic!("the third launch must queue at the ceiling");
    };
    assert_eq!(
        serde_json::to_value(queued.reason).unwrap(),
        "global-ceiling"
    );
    assert_eq!(manager.queue_depth(), 1);

    manager.cancel(&first).expect("cancel");
    wait_until("queued launch to start", WAIT, || {
        manager.queue_depth() == 0
    });
    wait_until("two running sessions", WAIT, || {
        running_count(&manager) == 2
    });
}

/// A single replay per ended session would leave one launch queued here.
#[test]
fn raising_the_ceiling_then_ending_a_session_starts_every_admissible_queued_launch() {
    let _settings = SettingsGuard::set_ceiling(1);
    let (manager, projects, _ws) = holding_manager("session_global_ceiling_loop");
    let live = started_id(launch(&manager, &projects[0]));
    assert!(matches!(launch(&manager, &projects[1]), Launch::Queued(_)));
    assert!(matches!(launch(&manager, &projects[2]), Launch::Queued(_)));
    assert_eq!(manager.queue_depth(), 2);

    let _raised = SettingsGuard::set_ceiling(3);
    manager.cancel(&live).expect("cancel");

    wait_until("both queued launches to start", WAIT, || {
        manager.queue_depth() == 0
    });
    wait_until("two running sessions", WAIT, || {
        running_count(&manager) == 2
    });
}

/// Without `drain_queue` nothing starts: no session ends, so no dequeue ever runs.
#[test]
fn draining_after_the_ceiling_is_raised_starts_the_queued_launches_under_their_own_project() {
    let _settings = SettingsGuard::set_ceiling(1);
    let (manager, projects, _ws) = holding_manager("session_drain_queue");
    started_id(launch(&manager, &projects[0]));
    assert!(matches!(launch(&manager, &projects[1]), Launch::Queued(_)));
    assert!(matches!(launch(&manager, &projects[2]), Launch::Queued(_)));
    manager.drain_queue();
    assert_eq!(manager.queue_depth(), 2);

    let _raised = SettingsGuard::set_ceiling(3);
    manager.drain_queue();

    assert_eq!(manager.queue_depth(), 0);
    wait_until("three running sessions", WAIT, || {
        running_count(&manager) == 3
    });
    let mut started: Vec<String> = manager
        .bus
        .recent(100, 0)
        .iter()
        .filter(|event| event["type"] == "session.dequeued")
        .map(|event| event["data"]["projectId"].as_str().unwrap().to_string())
        .collect();
    started.sort();
    let mut expected = vec![projects[1].clone(), projects[2].clone()];
    expected.sort();
    assert_eq!(started, expected);
}

const FULL_STREAM: &str = include_str!("../fixtures/fake_provider/stream_full.jsonl");
const FULL_EXPECTED: &str = include_str!("../fixtures/fake_provider/stream_full.expected.json");
const RECORD_KEYS: &[&str] = &[
    "status",
    "turns",
    "costUsd",
    "usage",
    "lastText",
    "tasks",
    "context",
    "effectivePermissionMode",
    "claudeSessionId",
    "providerSessionId",
    "model",
    "pendingQuestion",
    "workflowRunId",
    "eventCount",
    "autoClose",
];
const TIME_KEYS: &[&str] = &[
    "ts",
    "lastCompactedAt",
    "observedAt",
    "updatedAt",
    "startedAt",
];

fn without_times(value: &mut Value) {
    match value {
        Value::Object(map) => {
            map.retain(|key, _| !TIME_KEYS.contains(&key.as_str()));
            map.values_mut().for_each(without_times);
        }
        Value::Array(items) => items.iter_mut().for_each(without_times),
        _ => {}
    }
}

/// The stream of `stream_full.jsonl` leaves the record, stored events and bus events frozen in
/// `stream_full.expected.json`, whichever provider produced the messages.
#[test]
fn full_stream_produces_the_frozen_record_events_and_bus() {
    let session = harness("session_full_stream", |manager| manager);
    let runner: Arc<dyn ProcessRunner> =
        Arc::new(ScriptedProcessRunner::new().with_spawn_stdout(FULL_STREAM.as_bytes().to_vec()));
    let manager = SessionManager::load_with_runner(
        &session._ws.child("state"),
        session.bus.clone(),
        Arc::new(Projects::load(&session._ws.child("state"))),
        runner,
    );
    let harness = Harness { manager, ..session };
    let (session_id, bus, record) = run_session_with_record(&harness);
    let time = |key: &str| record[key].as_str().expect("a stored time").to_string();
    assert!(time("startedAt") <= time("lastActivityAt"));
    assert!(time("lastActivityAt") <= time("endedAt"));
    let bus: Vec<Value> = bus
        .into_iter()
        .filter(|event| event["type"] != CHANGES_EVENT)
        .collect();
    let project_dir = harness.project_dir.replace(BACKSLASH, "/");
    let stored: Vec<Value> = harness
        .manager
        .events(&session_id)
        .iter()
        .map(|event| scrub(event, &session_id, &project_dir))
        .collect();
    let mut selected = serde_json::Map::new();
    for key in RECORD_KEYS {
        selected.insert((*key).to_string(), record[*key].clone());
    }
    let mut actual = serde_json::json!({
        "record": selected,
        "storedEvents": stored,
        "bus": bus,
        "rateLimit": serde_json::to_value(harness.manager.rate_limit()).unwrap(),
    });
    without_times(&mut actual);
    let expected: Value = serde_json::from_str(FULL_EXPECTED).expect("expected json");
    assert_eq!(
        actual,
        expected,
        "actual:\n{}",
        serde_json::to_string_pretty(&actual).unwrap()
    );
}

const ALPHA_PROVIDER_ID: &str = "alpha";
const BETA_PROVIDER_ID: &str = "beta";
const AUTO_CONFIG: &str = include_str!("../fixtures/routing/queued_config.json");

/// New: a queued `auto` launch is routed again when it really starts, so a cooldown begun while it
/// waited moves it to the next provider, and only the launch that started is logged.
#[test]
fn a_queued_auto_launch_is_routed_when_it_starts() {
    let _settings = SettingsGuard::set_ceiling(1);
    let (manager, projects, ws) = holding_manager("session_queued_routing");
    let providers: Vec<_> = [ALPHA_PROVIDER_ID, BETA_PROVIDER_ID]
        .into_iter()
        .map(|id| {
            let provider = Arc::new(
                aidp_testkit::FakeProvider::new(FakeScript::new().delay(HOLD).exit_code(0))
                    .with_id(id),
            );
            manager.clone().with_provider(id, provider.clone());
            provider
        })
        .collect();
    let config = ProvidersConfig::from_config_json(&serde_json::from_str(AUTO_CONFIG).unwrap())
        .expect("config");
    manager.clone().with_providers_config(config);
    let auto = |project_id: &str| StartRequest {
        provider: Some(aidp_agents::models::constants::routing::AUTO_PROVIDER.to_string()),
        ..start_request(project_id.to_string())
    };

    let first = started_id(manager.start(auto(&projects[0])).expect("start"));
    assert_eq!(
        manager.get(&first).unwrap().provider.as_deref(),
        Some(ALPHA_PROVIDER_ID)
    );
    let Launch::Queued(queued) = manager.start(auto(&projects[1])).expect("start") else {
        panic!("the second launch must queue at the ceiling");
    };
    let decisions_path = crate::routing::decisions_file(&ws.child("state"));
    assert_eq!(
        std::fs::read_to_string(&decisions_path)
            .unwrap()
            .lines()
            .count(),
        1
    );

    manager.start_cooldown(ALPHA_PROVIDER_ID);
    manager.cancel(&first).expect("cancel");
    wait_until("queued launch to start", WAIT, || {
        manager.queue_depth() == 0
    });
    wait_until("queued launch to run", WAIT, || {
        manager.get(&queued.id).unwrap().status == SessionStatus::Running
    });

    assert_eq!(
        manager.get(&queued.id).unwrap().provider.as_deref(),
        Some(BETA_PROVIDER_ID)
    );
    assert_eq!(providers[1].launched().len(), 1);
    let text = std::fs::read_to_string(&decisions_path).unwrap();
    let decisions: Vec<Value> = text
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .filter(|line: &Value| line["event"] == "decision")
        .collect();
    let chosen: Vec<&str> = decisions
        .iter()
        .map(|line| line["chosen"].as_str().unwrap())
        .collect();
    assert_eq!(chosen, [ALPHA_PROVIDER_ID, BETA_PROVIDER_ID]);
}

const SUB_AGENT_STREAM: &str = include_str!("../fixtures/fake_provider/stream_sub_agent.jsonl");

/// The init event carries the capabilities; a sub-agent's events name their parent tool use, the main agent's do not.
#[test]
fn session_events_expose_capabilities_and_sub_agent_parents() {
    let nested = harness_with("session_sub_agent", SUB_AGENT_STREAM, |manager| manager);
    let (session_id, _) = run_session(&nested);
    let events = nested.manager.events(&session_id);
    let init = events
        .iter()
        .find(|event| event["subtype"] == "init")
        .unwrap();
    assert_eq!(init["slashCommands"], serde_json::json!(["compact"]));
    assert_eq!(init["skills"], serde_json::json!(["pdf"]));
    assert_eq!(init["agents"], serde_json::json!(["Explore"]));
    assert_eq!(init["mcpServers"][0]["status"], "connected");
    let text = |wanted: &str| {
        events
            .iter()
            .find(|event| event["text"] == wanted)
            .unwrap()
            .clone()
    };
    assert_eq!(text("from the sub-agent")["parentToolUseId"], "toolu_task");
    assert!(text("from the main agent").get("parentToolUseId").is_none());
}
