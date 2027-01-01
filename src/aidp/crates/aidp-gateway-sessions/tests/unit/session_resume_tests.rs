use std::time::Duration;

use super::*;
use aidp_agents::{AgentEvent, ProvidersConfig};
use aidp_core::process_runner::ScriptedProcessRunner;
use aidp_gateway_base::models::launch::Launch;
use aidp_gateway_base::models::origin::Origin;
use aidp_gateway_base::models::pending_question::PendingQuestion;
use aidp_gateway_base::models::start_request::StartRequest;
use aidp_testkit::models::fake_script::FakeScript;
use aidp_testkit::wait::wait_until;
use aidp_testkit::FakeProvider;
use aidp_testkit::{env_guard::EnvGuard, temp_workspace::TempWorkspace};

const TEST_NAME: &str = "session-resume";
const FAKE: &str = "fake";
const PROVIDER_SESSION: &str = "22222222-2222-4222-8222-222222222222";
const PROMPT: &str = "write the report";
const HOME: &str = "HOME";
const USERPROFILE: &str = "USERPROFILE";
const VAULT: &str = "AIDP_VAULT";
const OFF: &str = "off";
const WAIT: Duration = Duration::from_secs(10);
const HOLD: Duration = Duration::from_secs(60);
const DEQUEUED: &str = "session.dequeued";
const STARTED: &str = "session.started";
const UPDATED: &str = "session.updated";
const RECORD: &str = include_str!("../fixtures/claude_permissions/session.json");
const ANCESTOR: &str = "ancestor-session";
const ACCEPT_EDITS: &str = "acceptEdits";
const SECRET: &str = "s3cret-token-value";
const PRIOR_SPEND: f64 = 0.5;
const LAUNCH_TAG: &str = "launch";
const STARTED_TAG: &str = "started";
const TURN_ENDED_TAG: &str = "turn_ended";
const RESTARTED_TAG: &str = "daemon_restarted";

struct World {
    workspace: TempWorkspace,
    _environment: EnvGuard,
    project_id: String,
    project_dir: PathBuf,
}

struct Boot {
    manager: Arc<SessionManager>,
    bus: Arc<Bus>,
    provider: Arc<FakeProvider>,
}

fn world() -> World {
    let workspace = TempWorkspace::new(TEST_NAME);
    let environment = EnvGuard::with(&[
        (HOME, Some(workspace.path().to_str().unwrap())),
        (USERPROFILE, Some(workspace.path().to_str().unwrap())),
        (VAULT, Some(OFF)),
    ]);
    let state = workspace.child("state");
    std::fs::create_dir_all(&state).unwrap();
    let project_dir = workspace.child("project");
    std::fs::create_dir_all(&project_dir).unwrap();
    let project_id = Projects::load(&state).add(project_dir.to_str().unwrap()).id;
    World {
        workspace,
        _environment: environment,
        project_id,
        project_dir,
    }
}

fn script(with_session_id: bool) -> FakeScript {
    let script = if with_session_id {
        FakeScript::new().emit(AgentEvent::SessionStarted {
            provider_session_id: Some(PROVIDER_SESSION.to_string()),
            model: None,
            permission_mode: None,
            tools: json!([]),
        })
    } else {
        FakeScript::new()
    };
    script.delay(HOLD)
}

fn boot(world: &World, provider: FakeProvider) -> Boot {
    let state = world.workspace.child("state");
    let bus = Arc::new(Bus::new());
    let provider = Arc::new(provider);
    let config = ProvidersConfig {
        default: Some(FAKE.to_string()),
        ..ProvidersConfig::default()
    };
    let manager = SessionManager::load_with_runner(
        &state,
        bus.clone(),
        Arc::new(Projects::load(&state)),
        Arc::new(ScriptedProcessRunner::new()),
    )
    .with_provider(FAKE, provider.clone())
    .with_providers_config(config);
    Boot {
        manager,
        bus,
        provider,
    }
}

fn request(world: &World) -> StartRequest {
    StartRequest {
        project_id: world.project_id.clone(),
        engine: Some(ENGINE_PROMPT.to_string()),
        prompt: Some(PROMPT.to_string()),
        origin: Some(Origin::new("ui")),
        env: BTreeMap::from([("RESUME_TEST".to_string(), "kept".to_string())]),
        ..StartRequest::default()
    }
}

fn status_of(manager: &SessionManager, id: &str) -> SessionStatus {
    manager.get(id).unwrap().status
}

/// Starts a free-standing session and waits until its provider session id is on the record.
fn started(world: &World, boot: &Boot, with_session_id: bool) -> String {
    started_with(world, boot, with_session_id, |_| {})
}

fn started_with(
    world: &World,
    boot: &Boot,
    with_session_id: bool,
    edit: impl FnOnce(&mut StartRequest),
) -> String {
    let mut launch = request(world);
    edit(&mut launch);
    let Launch::Started(record) = boot.manager.start(launch).unwrap() else {
        panic!("the launch must start");
    };
    if with_session_id {
        wait_until("the provider session id", WAIT, || {
            boot.manager
                .get(&record.id)
                .is_some_and(|found| found.provider_session_id.is_some())
        });
    }
    record.id.clone()
}

fn events_of(boot: &Boot, kind: &str) -> Vec<Value> {
    boot.bus
        .recent(1000, 0)
        .into_iter()
        .filter(|event| event["type"] == kind)
        .collect()
}

/// A clean stop then start relaunches a free-standing session under its own id, asking the provider
/// to resume its session and sending no prompt.
#[test]
fn a_clean_restart_resumes_a_free_standing_session_under_the_same_id() {
    let world = world();
    let first = boot(&world, aidp_testkit::FakeProvider::new(script(true)));
    let id = started(&world, &first, true);
    assert_eq!(first.provider.messages(), vec![PROMPT.to_string()]);
    first.manager.try_shutdown().unwrap();
    let stopped = first.manager.get(&id).unwrap();
    assert_eq!(stopped.status, SessionStatus::Queued);
    assert!(stopped.resumed && stopped.ended_at.is_none());
    wait_until("the queued update", WAIT, || {
        events_of(&first, UPDATED)
            .iter()
            .any(|event| event["data"]["status"] == "queued")
    });
    let update = events_of(&first, UPDATED).pop().unwrap();
    assert_eq!(update["data"]["status"], "queued");
    assert_eq!(update["data"]["resumed"], true);
    drop(first);

    let second = boot(&world, aidp_testkit::FakeProvider::new(script(true)));
    assert_eq!(status_of(&second.manager, &id), SessionStatus::Queued);
    assert_eq!(second.manager.queue_depth(), 1);
    assert!(second.provider.launched().is_empty());
    second.manager.drain_resumed();
    wait_until("the resumed session to run", WAIT, || {
        status_of(&second.manager, &id) == SessionStatus::Idle
    });
    let launched = second.provider.launched();
    assert_eq!(launched.len(), 1);
    assert_eq!(
        launched[0].resume_session_id.as_deref(),
        Some(PROVIDER_SESSION)
    );
    assert_eq!(
        launched[0].env.get("RESUME_TEST").map(String::as_str),
        Some("kept")
    );
    assert!(second.provider.messages().is_empty());
    let resumed = second.manager.get(&id).unwrap();
    assert!(resumed.resumed);
    assert_eq!(resumed.prompt, PROMPT);
    assert_eq!(
        resumed.provider_session_id.as_deref(),
        Some(PROVIDER_SESSION)
    );
    assert_eq!(second.manager.list(None, None, 10).len(), 1);
    assert_eq!(second.manager.queue_depth(), 0);
    assert_eq!(
        events_of(&second, STARTED)[0]["data"]["sessionId"],
        id.as_str()
    );
    let dequeued = events_of(&second, DEQUEUED);
    assert_eq!(dequeued[0]["data"]["reason"], "started");
    assert_eq!(dequeued[0]["data"]["sessionId"], id.as_str());
    let journal = crate::session_db::transitions_of(&second.manager.database, &id);
    let tags: Vec<_> = journal.iter().map(|(_, tag, to)| (*tag, *to)).collect();
    assert_eq!(
        tags[tags.len() - 4..],
        [
            (RESTARTED_TAG, SessionStatus::Queued),
            (LAUNCH_TAG, SessionStatus::Starting),
            (STARTED_TAG, SessionStatus::Running),
            (TURN_ENDED_TAG, SessionStatus::Idle),
        ]
    );
    second.manager.try_shutdown().unwrap();
}

/// A session resumed once ends orphaned at the next restart, never relaunched twice.
#[test]
fn a_second_restart_orphans_a_session_already_resumed() {
    let world = world();
    let first = boot(&world, aidp_testkit::FakeProvider::new(script(true)));
    let id = started(&world, &first, true);
    first.manager.try_shutdown().unwrap();
    drop(first);
    let second = boot(&world, aidp_testkit::FakeProvider::new(script(true)));
    second.manager.drain_resumed();
    wait_until("the resumed session to run", WAIT, || {
        status_of(&second.manager, &id) == SessionStatus::Idle
    });
    second.manager.try_shutdown().unwrap();
    let ended = second.manager.get(&id).unwrap();
    assert_eq!(ended.status, SessionStatus::Orphaned);
    assert!(ended.resumed && ended.ended_at.is_some());
    drop(second);
    let third = boot(&world, aidp_testkit::FakeProvider::new(script(true)));
    assert_eq!(status_of(&third.manager, &id), SessionStatus::Orphaned);
    assert_eq!(third.manager.queue_depth(), 0);
    third.manager.drain_resumed();
    assert!(third.provider.launched().is_empty());
}

/// A provider that cannot resume leaves the session orphaned by the stop.
#[test]
fn a_provider_without_resume_orphans_the_session() {
    let world = world();
    let first = boot(
        &world,
        aidp_testkit::FakeProvider::new(script(true)).without_resume(),
    );
    let id = started(&world, &first, true);
    first.manager.try_shutdown().unwrap();
    assert_eq!(status_of(&first.manager, &id), SessionStatus::Orphaned);
    drop(first);
    let second = boot(&world, aidp_testkit::FakeProvider::new(script(true)));
    assert_eq!(status_of(&second.manager, &id), SessionStatus::Orphaned);
    assert_eq!(second.manager.queue_depth(), 0);
}

/// A session whose provider left the config meanwhile cannot be resumed by a provider it never ran on.
#[test]
fn a_session_whose_provider_is_no_longer_registered_is_orphaned() {
    let world = world();
    let first = boot(&world, aidp_testkit::FakeProvider::new(script(true)));
    let id = started(&world, &first, true);
    Arc::make_mut(lock(&first.manager.index).get_mut(&id).unwrap()).provider =
        Some("removed".to_string());
    first.manager.try_shutdown().unwrap();
    assert_eq!(status_of(&first.manager, &id), SessionStatus::Orphaned);
    drop(first);
    let second = boot(&world, aidp_testkit::FakeProvider::new(script(true)));
    assert_eq!(status_of(&second.manager, &id), SessionStatus::Orphaned);
    assert_eq!(second.manager.queue_depth(), 0);
}

/// A stop before the provider reported its session id has nothing to resume.
#[test]
fn a_session_without_a_provider_session_id_is_orphaned() {
    let world = world();
    let first = boot(&world, aidp_testkit::FakeProvider::new(script(false)));
    let id = started(&world, &first, false);
    first.manager.try_shutdown().unwrap();
    assert_eq!(status_of(&first.manager, &id), SessionStatus::Orphaned);
    assert!(first
        .manager
        .get(&id)
        .unwrap()
        .provider_session_id
        .is_none());
}

/// A workspace that disappeared before the stop leaves the session orphaned.
#[test]
fn a_session_whose_workspace_is_gone_is_orphaned() {
    let world = world();
    let first = boot(&world, aidp_testkit::FakeProvider::new(script(true)));
    let id = started(&world, &first, true);
    std::fs::remove_dir_all(&world.project_dir).unwrap();
    first.manager.try_shutdown().unwrap();
    assert_eq!(status_of(&first.manager, &id), SessionStatus::Orphaned);
}

/// A workspace that disappeared between the stop and the relaunch fails the queued launch visibly.
#[test]
fn a_workspace_lost_before_the_relaunch_fails_the_queued_session() {
    let world = world();
    let first = boot(&world, aidp_testkit::FakeProvider::new(script(true)));
    let id = started(&world, &first, true);
    first.manager.try_shutdown().unwrap();
    drop(first);
    std::fs::remove_dir_all(&world.project_dir).unwrap();
    let second = boot(&world, aidp_testkit::FakeProvider::new(script(true)));
    second.manager.drain_resumed();
    let failed = second.manager.get(&id).unwrap();
    assert_eq!(failed.status, SessionStatus::Failed);
    assert!(failed
        .last_text
        .is_some_and(|text| text.contains("workspace")));
    assert!(second.provider.launched().is_empty());
}

/// A busy workspace keeps the resumed session queued; it relaunches once the lane frees.
#[test]
fn a_busy_workspace_keeps_the_resumed_session_queued_until_it_drains() {
    let world = world();
    let first = boot(&world, aidp_testkit::FakeProvider::new(script(true)));
    let id = started(&world, &first, true);
    first.manager.try_shutdown().unwrap();
    drop(first);
    let second = boot(&world, aidp_testkit::FakeProvider::new(script(true)));
    let Launch::Started(other) = second.manager.start(request(&world)).unwrap() else {
        panic!("the lane is free: the resumed session is queued, not live");
    };
    second.manager.drain_resumed();
    assert_eq!(status_of(&second.manager, &id), SessionStatus::Queued);
    assert_eq!(second.manager.queue_depth(), 1);
    assert_eq!(second.provider.launched().len(), 1);
    second.manager.cancel(&other.id).unwrap();
    wait_until("the resumed session to drain", WAIT, || {
        status_of(&second.manager, &id) == SessionStatus::Idle
    });
    let launched = second.provider.launched();
    assert_eq!(launched.len(), 2);
    assert_eq!(
        launched[1].resume_session_id.as_deref(),
        Some(PROVIDER_SESSION)
    );
    second.manager.try_shutdown().unwrap();
}

/// A session that asked a question resumes with the stale question cleared.
#[test]
fn a_resumed_session_drops_the_question_that_died_with_its_agent() {
    let world = world();
    let first = boot(&world, aidp_testkit::FakeProvider::new(script(true)));
    let id = started(&world, &first, true);
    let question = PendingQuestion {
        tool_use_id: "tool".to_string(),
        questions: json!([]),
        permission_request_id: None,
        control_request_id: None,
    };
    assert!(first.manager.ask_question(&id, question));
    first.manager.try_shutdown().unwrap();
    let stopped = first.manager.get(&id).unwrap();
    assert_eq!(stopped.status, SessionStatus::Queued);
    assert!(stopped.pending_question.is_none());
}

/// Stops a started session cleanly and boots again: the session waits queued under its own id.
fn requeued(world: &World) -> (Boot, String) {
    let first = boot(world, aidp_testkit::FakeProvider::new(script(true)));
    let id = started(world, &first, true);
    first.manager.try_shutdown().unwrap();
    drop(first);
    let second = boot(world, aidp_testkit::FakeProvider::new(script(true)));
    assert_eq!(status_of(&second.manager, &id), SessionStatus::Queued);
    assert_eq!(second.manager.queue_depth(), 1);
    (second, id)
}

fn assert_cancelled_with_its_record(second: &Boot, id: &str) {
    let cancelled = second.manager.get(id).unwrap();
    assert_eq!(cancelled.status, SessionStatus::Cancelled);
    assert!(cancelled.ended_at.is_some());
    assert_eq!(cancelled.prompt, PROMPT);
    assert_eq!(second.manager.queue_depth(), 0);
    assert!(second.manager.events_file(id).exists());
    assert_eq!(second.manager.list(None, None, 10).len(), 1);
}

/// Cancelling a requeued session through the queue keeps what it did and only ends it.
#[test]
fn a_queue_cancel_of_a_requeued_session_keeps_the_record() {
    let world = world();
    let (second, id) = requeued(&world);
    assert!(second.manager.queue_cancel(&id).unwrap().is_some());
    assert_cancelled_with_its_record(&second, &id);
    assert_eq!(
        events_of(&second, DEQUEUED).pop().unwrap()["data"]["reason"],
        "cancelled"
    );
}

/// The session cancel of a requeued session ends it cancelled rather than deleting it.
#[test]
fn a_cancel_of_a_requeued_session_keeps_the_record() {
    let world = world();
    let (second, id) = requeued(&world);
    second.manager.cancel(&id).unwrap();
    assert_cancelled_with_its_record(&second, &id);
}

/// An explicit delete of a requeued session still removes it with its rows.
#[test]
fn a_delete_of_a_requeued_session_removes_it() {
    let world = world();
    let (second, id) = requeued(&world);
    assert!(second.manager.delete(&id).unwrap());
    assert!(second.manager.get(&id).is_none());
    assert!(!second.manager.events_file(&id).exists());
    assert_eq!(second.manager.queue_depth(), 0);
}

fn relaunched(world: &World, first: Boot, id: &str) -> Boot {
    first.manager.try_shutdown().unwrap();
    drop(first);
    let second = boot(world, aidp_testkit::FakeProvider::new(script(true)));
    second.manager.drain_resumed();
    wait_until("the resumed session to run", WAIT, || {
        status_of(&second.manager, id) == SessionStatus::Idle
    });
    second
}

/// A relaunch asks the agent for what is left of the budget, never the whole cap again.
#[test]
fn a_relaunch_passes_the_remaining_budget() {
    let world = world();
    let first = boot(&world, aidp_testkit::FakeProvider::new(script(true)));
    let id = started_with(&world, &first, true, |launch| {
        launch.max_budget_usd = Some(1.0)
    });
    assert_eq!(first.provider.launched()[0].max_budget_usd, Some(1.0));
    first
        .manager
        .update(&id, |record| record.cost_usd = Some(0.4));
    let second = relaunched(&world, first, &id);
    let budget = second.provider.launched()[0].max_budget_usd.unwrap();
    assert!((budget - 0.6).abs() < 1e-9, "{budget}");
    assert_eq!(second.manager.get(&id).unwrap().max_budget_usd, Some(1.0));
}

/// A session that spent its whole budget is orphaned by the stop, not relaunched with nothing left.
#[test]
fn a_session_with_no_budget_left_is_orphaned_by_the_stop() {
    let world = world();
    let first = boot(&world, aidp_testkit::FakeProvider::new(script(true)));
    let id = started_with(&world, &first, true, |launch| {
        launch.max_budget_usd = Some(1.0)
    });
    first
        .manager
        .update(&id, |record| record.cost_usd = Some(1.0));
    first.manager.try_shutdown().unwrap();
    assert_eq!(status_of(&first.manager, &id), SessionStatus::Orphaned);
}

/// A relaunch ignores the stored `contextFrom`: a chain that would now be refused cannot fail it.
#[test]
fn a_relaunch_skips_the_context_chain() {
    let world = world();
    let first = boot(&world, aidp_testkit::FakeProvider::new(script(true)));
    let id = started(&world, &first, true);
    let mut ancestor: SessionRecord = serde_json::from_str(RECORD).unwrap();
    ancestor.id = ANCESTOR.to_string();
    ancestor.status = SessionStatus::Done;
    ancestor.context_from = Some(id.clone());
    crate::session_db::save(&first.manager.database, &ancestor).unwrap();
    let mut stored = crate::session_db::launch_request(&first.manager.database, &id).unwrap();
    stored["contextFrom"] = json!(ANCESTOR);
    crate::session_db::save_launch_request(&first.manager.database, &id, &stored).unwrap();
    let second = relaunched(&world, first, &id);
    assert_eq!(second.provider.launched().len(), 1);
}

/// A relaunch uses the permission mode the agent ended with when it is a known one.
#[test]
fn a_relaunch_uses_the_effective_permission_mode() {
    let world = world();
    let mode_script = FakeScript::new()
        .emit(AgentEvent::SessionStarted {
            provider_session_id: Some(PROVIDER_SESSION.to_string()),
            model: None,
            permission_mode: Some(ACCEPT_EDITS.to_string()),
            tools: json!([]),
        })
        .delay(HOLD);
    let first = boot(&world, aidp_testkit::FakeProvider::new(mode_script));
    let id = started(&world, &first, true);
    wait_until("the effective mode", WAIT, || {
        first
            .manager
            .get(&id)
            .is_some_and(|record| record.effective_permission_mode.is_some())
    });
    let second = relaunched(&world, first, &id);
    assert_eq!(
        second.provider.launched()[0].permission_mode,
        PermissionMode::AcceptEdits
    );
}

fn turn_script(cost_usd: f64, is_error: bool) -> FakeScript {
    FakeScript::new()
        .emit(AgentEvent::SessionStarted {
            provider_session_id: Some(PROVIDER_SESSION.to_string()),
            model: None,
            permission_mode: None,
            tools: json!([]),
        })
        .emit(AgentEvent::TurnEnded {
            is_error,
            subtype: None,
            result: String::new(),
            cost_usd: Some(cost_usd),
            usage: None,
            duration_ms: None,
        })
        .delay(HOLD)
}

fn cost_of(boot: &Boot, id: &str) -> f64 {
    boot.manager.get(id).unwrap().cost_usd.unwrap()
}

/// A turn that failed after a relaunch proves nothing: the next stop still orphans the session.
#[test]
fn a_failed_turn_after_a_relaunch_keeps_the_guard() {
    let world = world();
    let first = boot(
        &world,
        aidp_testkit::FakeProvider::new(turn_script(PRIOR_SPEND, false)),
    );
    let id = started(&world, &first, true);
    wait_until("the first turn", WAIT, || {
        first.manager.get(&id).unwrap().turns == 1
    });
    assert_eq!(cost_of(&first, &id), PRIOR_SPEND);
    first.manager.try_shutdown().unwrap();
    drop(first);

    let second = boot(
        &world,
        aidp_testkit::FakeProvider::new(turn_script(0.2, true)),
    );
    second.manager.drain_resumed();
    wait_until("the failed turn", WAIT, || {
        second.manager.get(&id).unwrap().turns == 2
    });
    assert!((cost_of(&second, &id) - 0.7).abs() < 1e-9);
    assert!(second.manager.get(&id).unwrap().resumed);
    second.manager.try_shutdown().unwrap();
    assert_eq!(status_of(&second.manager, &id), SessionStatus::Orphaned);
}

/// The CLI reports its cost per process: a relaunch adds it to what the session had spent, across
/// every later restart, and the first completed turn after a relaunch lets the session resume again.
#[test]
fn a_relaunch_keeps_the_spend_and_a_completed_turn_clears_the_guard() {
    let world = world();
    let first = boot(
        &world,
        aidp_testkit::FakeProvider::new(turn_script(PRIOR_SPEND, false)),
    );
    let id = started(&world, &first, true);
    wait_until("the first turn", WAIT, || {
        first.manager.get(&id).unwrap().turns == 1
    });
    first.manager.try_shutdown().unwrap();
    drop(first);

    let second = boot(
        &world,
        aidp_testkit::FakeProvider::new(turn_script(0.2, false)),
    );
    second.manager.drain_resumed();
    wait_until("the turn that clears the guard", WAIT, || {
        let record = second.manager.get(&id).unwrap();
        record.turns == 2 && !record.resumed
    });
    assert!((cost_of(&second, &id) - 0.7).abs() < 1e-9);
    second.manager.try_shutdown().unwrap();
    assert_eq!(status_of(&second.manager, &id), SessionStatus::Queued);
    drop(second);

    let third = boot(
        &world,
        aidp_testkit::FakeProvider::new(turn_script(0.1, false)),
    );
    third.manager.drain_resumed();
    wait_until("the third process turn", WAIT, || {
        third.manager.get(&id).unwrap().turns == 3
    });
    assert!((cost_of(&third, &id) - 0.8).abs() < 1e-9);
    third.manager.try_shutdown().unwrap();
}

fn stored_request(boot: &Boot, id: &str) -> Option<Value> {
    crate::session_db::launch_request(&boot.manager.database, id)
}

fn started_with_secret(world: &World, boot: &Boot) -> String {
    started_with(world, boot, true, |launch| {
        launch
            .env
            .insert("API_TOKEN".to_string(), SECRET.to_string());
    })
}

/// The stored request keeps the secrets of the launch only while the session can still be replayed,
/// and holds neither the prompt nor the inputs the cold row already has.
#[test]
fn the_stored_request_is_slim_kept_through_a_relaunch_and_cleared_at_the_end() {
    let world = world();
    let first = boot(&world, aidp_testkit::FakeProvider::new(script(true)));
    let id = started_with_secret(&world, &first);
    let stored = stored_request(&first, &id).unwrap();
    assert!(stored["prompt"].is_null() && stored["inputs"].is_null());
    assert_eq!(stored["env"]["API_TOKEN"], SECRET);
    assert!(!stored.to_string().contains(PROMPT));
    let second = relaunched(&world, first, &id);
    assert!(stored_request(&second, &id).is_some());
    assert_eq!(second.manager.get(&id).unwrap().prompt, PROMPT);
    second.manager.cancel(&id).unwrap();
    wait_until("the cancel", WAIT, || {
        status_of(&second.manager, &id) == SessionStatus::Cancelled
    });
    assert!(stored_request(&second, &id).is_none());
}

/// A stop that orphans the session drops its stored request with it.
#[test]
fn an_orphaned_session_keeps_no_stored_request() {
    let world = world();
    let first = boot(
        &world,
        aidp_testkit::FakeProvider::new(script(true)).without_resume(),
    );
    let id = started_with_secret(&world, &first);
    assert!(stored_request(&first, &id).is_some());
    first.manager.try_shutdown().unwrap();
    assert_eq!(status_of(&first.manager, &id), SessionStatus::Orphaned);
    assert!(stored_request(&first, &id).is_none());
}

/// A boot that finds the session still live (a crash) orphans it and drops the stored request.
#[test]
fn a_boot_that_orphans_a_session_drops_its_stored_request() {
    let world = world();
    let first = boot(&world, aidp_testkit::FakeProvider::new(script(true)));
    let id = started_with_secret(&world, &first);
    drop(first);
    let second = boot(&world, aidp_testkit::FakeProvider::new(script(true)));
    assert_eq!(status_of(&second.manager, &id), SessionStatus::Orphaned);
    assert!(stored_request(&second, &id).is_none());
}

/// No record, list, queue or event output carries the stored request or its secrets.
#[test]
fn no_public_output_carries_the_stored_request() {
    let world = world();
    let first = boot(&world, aidp_testkit::FakeProvider::new(script(true)));
    let id = started_with_secret(&world, &first);
    first.manager.try_shutdown().unwrap();
    drop(first);
    let second = boot(&world, aidp_testkit::FakeProvider::new(script(true)));
    second.manager.drain_resumed();
    wait_until("the resumed session to run", WAIT, || {
        status_of(&second.manager, &id) == SessionStatus::Idle
    });
    let outputs = [
        serde_json::to_string(&second.manager.get(&id).unwrap()).unwrap(),
        serde_json::to_string(&second.manager.list(None, None, 10)).unwrap(),
        serde_json::to_string(&second.manager.queue_list(None)).unwrap(),
        serde_json::to_string(&second.bus.recent(1000, 0)).unwrap(),
    ];
    for output in outputs {
        assert!(!output.contains(SECRET));
    }
    second.manager.try_shutdown().unwrap();
}
