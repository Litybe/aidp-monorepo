use std::time::{Duration, Instant};

use super::*;
use aidp_agents::{AgentEvent, ProvidersConfig};
use aidp_core::process_runner::ScriptedProcessRunner;
use aidp_testkit::fake_provider::FakeProvider;
use aidp_testkit::fake_provider_script::FakeScript;
use aidp_testkit::{EnvGuard, TempWorkspace};

const TEST_NAME: &str = "session-relaunch";
const FAKE: &str = "fake";
const PROVIDER_SESSION: &str = "33333333-3333-4333-8333-333333333333";
const PROMPT: &str = "write the report";
const FOLLOW_UP: &str = "go on";
const HOME: &str = "HOME";
const USERPROFILE: &str = "USERPROFILE";
const VAULT: &str = "AIDP_VAULT";
const OFF: &str = "off";
const MODEL: &str = "sonnet";
const PLAN: &str = "plan";
const TOOL: &str = "tool-1";
const DENIED_COMMAND: &str = "curl";
const DENIED_SERVER: &str = "github";
const DENIED_TOOL: &str = "create_issue";
const PAGE: usize = 100;
const WAIT: Duration = Duration::from_secs(10);
const POLL: Duration = Duration::from_millis(20);
const HOLD: Duration = Duration::from_secs(60);

struct World {
    manager: Arc<SessionManager>,
    provider: Arc<FakeProvider>,
    id: String,
    _environment: EnvGuard,
    _workspace: TempWorkspace,
}

fn started_event() -> AgentEvent {
    AgentEvent::SessionStarted {
        provider_session_id: Some(PROVIDER_SESSION.to_string()),
        model: None,
        permission_mode: None,
        tools: json!([]),
    }
}

/// A chat of the Studio at work: its agent reported its session id and holds its turn.
fn world(provider: FakeProvider) -> World {
    let workspace = TempWorkspace::new(TEST_NAME);
    let home = workspace.path().to_str().unwrap().to_string();
    let environment = EnvGuard::with(&[
        (HOME, Some(home.as_str())),
        (USERPROFILE, Some(home.as_str())),
        (VAULT, Some(OFF)),
    ]);
    let state = workspace.child("state");
    std::fs::create_dir_all(&state).unwrap();
    let project = workspace.child("project");
    std::fs::create_dir_all(&project).unwrap();
    let projects = Projects::load(&state);
    let project_id = projects.add(project.to_str().unwrap()).id;
    let provider = Arc::new(provider);
    let manager = SessionManager::load_with_runner(
        &state,
        Arc::new(Bus::new()),
        Arc::new(projects),
        Arc::new(ScriptedProcessRunner::new()),
    )
    .with_provider(FAKE, provider.clone())
    .with_providers_config(ProvidersConfig {
        default: Some(FAKE.to_string()),
        ..ProvidersConfig::default()
    });
    let launch = StartRequest {
        project_id,
        engine: Some(ENGINE_PROMPT.to_string()),
        prompt: Some(PROMPT.to_string()),
        effort: Some(EffortLevel::High.as_str().to_string()),
        auto_close: Some(false),
        origin: Some(Origin::new("studio-chat")),
        ..StartRequest::default()
    };
    let Launch::Started(record) = manager.start(launch).unwrap() else {
        panic!("the launch must start");
    };
    let world = World {
        manager,
        provider,
        id: record.id.clone(),
        _environment: environment,
        _workspace: workspace,
    };
    wait_until(
        || world.record().provider_session_id.is_some(),
        "the provider session id",
    );
    world
}

fn holding() -> FakeProvider {
    FakeProvider::new(
        FakeScript::new()
            .emit(started_event())
            .text("hi")
            .delay(HOLD),
    )
}

impl World {
    fn record(&self) -> SessionRecord {
        self.manager.get(&self.id).unwrap()
    }

    fn texts(&self, kind: SessionEventKind) -> usize {
        self.manager
            .events(&self.id)
            .iter()
            .filter(|event| event["kind"] == kind.as_str())
            .count()
    }
}

fn wait_until(mut done: impl FnMut() -> bool, what: &str) {
    let deadline = Instant::now() + WAIT;
    while !done() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(POLL);
    }
}

/// Another effort restarts the agent on its own conversation; the session, its first prompt and its
/// history stay, and no second session appears.
#[test]
fn a_new_effort_keeps_the_session_and_its_history() {
    let world = world(holding());
    wait_until(
        || world.texts(SessionEventKind::Text) == 1,
        "the first answer",
    );
    let mut cursor = EventCursor::default();
    let read = world.manager.events_page(&world.id, &mut cursor, PAGE);
    assert!(!read.is_empty());
    let change = StartRequest {
        effort: Some(EffortLevel::Medium.as_str().to_string()),
        follow_up: Some(FOLLOW_UP.to_string()),
        ..StartRequest::default()
    };
    let relaunched = world.manager.relaunch(&world.id, change).unwrap();
    assert_eq!(relaunched.id, world.id);
    assert_eq!(relaunched.status, SessionStatus::Running);
    assert_eq!(
        relaunched.effort.as_deref(),
        Some(EffortLevel::Medium.as_str())
    );
    assert_eq!(relaunched.prompt, PROMPT);
    assert!(relaunched.ended_at.is_none());
    assert_eq!(world.manager.list(None, None, 10).len(), 1);
    assert!(!world.manager.is_relaunching(&world.id));
    wait_until(
        || {
            world.manager.bus.recent(1_000, 0).iter().any(|event| {
                event["type"] == EVENT_SESSION_ENDED
                    && event["data"][SESSION_RELAUNCHING_KEY] == true
            })
        },
        "the end of the stopped agent marked as a relaunch",
    );
    let launched = world.provider.launched();
    assert_eq!(launched.len(), 2);
    assert_eq!(
        launched[1].effort.as_deref(),
        Some(EffortLevel::Medium.as_str())
    );
    assert_eq!(
        launched[1].resume_session_id.as_deref(),
        Some(PROVIDER_SESSION)
    );
    assert_eq!(
        world.provider.messages(),
        vec![PROMPT.to_string(), FOLLOW_UP.to_string()]
    );
    wait_until(
        || world.texts(SessionEventKind::Text) == 2,
        "both answers in the history",
    );
    let next = world.manager.events_page(&world.id, &mut cursor, PAGE);
    assert!(next
        .iter()
        .any(|event| event["kind"] == SessionEventKind::UserMessage.as_str()));
    let from_start = world
        .manager
        .events_page(&world.id, &mut EventCursor::default(), usize::MAX);
    assert_eq!(from_start[..read.len()], read[..]);
    let stored = crate::session_db::get(&world.manager.database, &world.id).unwrap();
    assert_eq!(stored.status, SessionStatus::Running);
    world.manager.shutdown();
}

/// A tool cut by the relaunch is closed in the history, and only the new agent counts as active.
#[test]
fn a_tool_cut_by_the_relaunch_does_not_stay_running() {
    let script = FakeScript::new()
        .emit(started_event())
        .emit(AgentEvent::ToolUse {
            id: TOOL.to_string(),
            name: "Task".to_string(),
            input: json!({ "description": "look" }),
        })
        .delay(HOLD);
    let world = world(FakeProvider::new(script));
    wait_until(
        || world.texts(SessionEventKind::ToolUse) == 1,
        "the running tool",
    );
    let turns = world.record().turns;
    let relaunched = world
        .manager
        .relaunch(&world.id, StartRequest::default())
        .unwrap();
    assert_eq!(relaunched.turns, turns + 1);
    let history = world.manager.events(&world.id);
    let result = history
        .iter()
        .find(|event| event["kind"] == SessionEventKind::ToolResult.as_str())
        .unwrap();
    assert_eq!(result["toolUseId"], TOOL);
    assert_eq!(result["isError"], true);
    let live = world.manager.live_events(&world.id).unwrap();
    assert!(live.len() < history.len());
    world.manager.shutdown();
}

/// Without a message the agent comes back idle: nothing is said in the user's name.
#[test]
fn a_relaunch_without_a_message_waits_idle() {
    let world = world(holding());
    let change = StartRequest {
        model: Some(MODEL.to_string()),
        ..StartRequest::default()
    };
    let relaunched = world.manager.relaunch(&world.id, change).unwrap();
    assert_eq!(relaunched.status, SessionStatus::Idle);
    assert_eq!(relaunched.model.as_deref(), Some(MODEL));
    assert_eq!(world.provider.messages(), vec![PROMPT.to_string()]);
    world.manager.shutdown();
}

/// What the change denies reaches the relaunched agent, beside the MCP configuration of the record.
#[test]
fn a_relaunch_keeps_the_restrictions_of_the_change() {
    let world = world(holding());
    let limits = crate::models::mcp_launch_limits::McpLaunchLimits {
        strict_mcp_config: Some(true),
        denied_shell_commands: vec![DENIED_COMMAND.to_string()],
        denied_mcp_tools: [(DENIED_SERVER.to_string(), vec![DENIED_TOOL.to_string()])].into(),
        ..Default::default()
    };
    let change = StartRequest {
        limits: limits.clone(),
        ..StartRequest::default()
    };
    world.manager.relaunch(&world.id, change).unwrap();
    let spec = world.provider.launched().pop().unwrap();
    assert_eq!(spec.strict_mcp_config, limits.strict_mcp_config);
    assert_eq!(spec.denied_shell_commands, limits.denied_shell_commands);
    assert_eq!(spec.denied_mcp_tools, limits.denied_mcp_tools);
    world.manager.shutdown();
}

/// An ended session starts again under its own id, in the mode asked for, and its row is reopened.
#[test]
fn an_ended_session_is_reopened() {
    let world = world(holding());
    world.manager.cancel(&world.id).unwrap();
    wait_until(
        || !world.manager.is_running(&world.id),
        "the end of the session",
    );
    assert_eq!(world.record().status, SessionStatus::Cancelled);
    let change = StartRequest {
        permission_mode: Some(PLAN.to_string()),
        follow_up: Some(FOLLOW_UP.to_string()),
        ..StartRequest::default()
    };
    let relaunched = world.manager.relaunch(&world.id, change).unwrap();
    assert_eq!(relaunched.id, world.id);
    assert_eq!(relaunched.permission_mode, PLAN);
    assert_eq!(
        world.provider.launched()[1].permission_mode,
        PermissionMode::Plan
    );
    let stored = crate::session_db::get(&world.manager.database, &world.id).unwrap();
    assert!(stored.status.is_live() && stored.ended_at.is_none());
    assert_eq!(world.manager.list(None, None, 10).len(), 1);
    world.manager.shutdown();
}

/// A relaunch the provider cannot do is refused before the running agent is touched.
#[test]
fn a_refused_relaunch_leaves_the_session_running() {
    let world = world(holding().without_resume());
    assert!(world
        .manager
        .relaunch(&world.id, StartRequest::default())
        .is_err());
    assert_eq!(world.record().status, SessionStatus::Running);
    assert_eq!(world.provider.launched().len(), 1);
    world.manager.shutdown();
}
