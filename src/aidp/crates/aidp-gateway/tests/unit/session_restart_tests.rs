use super::*;
use aidp_agents::{AgentControl, AgentError, ExitReason};
use aidp_core::process_runner::ScriptedProcessRunner;
use aidp_testkit::{EnvGuard, TempWorkspace};

const RECORD: &str = include_str!("../fixtures/claude_permissions/session.json");
const TEST_NAME: &str = "session-restart";
const STATE: &str = "state";
const HOME: &str = "HOME";
const USERPROFILE: &str = "USERPROFILE";
const VAULT: &str = "AIDP_VAULT";
const OFF: &str = "off";
const PROVIDER_SESSION: &str = "11111111-1111-4111-8111-111111111111";
const RUN_KIND: &str = "run";
const PR_FIX_KIND: &str = "pr-fix";
const FLOW_KIND: &str = "flow";
const CRON_KIND: &str = "cron";
const API_KIND: &str = "api";
const UI_KIND: &str = "ui";
const ENGINE_V7: &str = "v7";

struct ExitingControl;

impl AgentControl for ExitingControl {
    fn cancel(&self) -> Result<(), AgentError> {
        Ok(())
    }
    fn wait(&self) -> Result<ExitReason, AgentError> {
        Ok(ExitReason::Cancelled)
    }
    fn reply_permission(&self, _: &str, _: bool) -> Result<(), AgentError> {
        Err(AgentError::UnsupportedControl)
    }
}

fn record_of(origin_kind: &str, edit: impl FnOnce(&mut SessionRecord)) -> SessionRecord {
    let mut record: SessionRecord = serde_json::from_str(RECORD).unwrap();
    record.origin = Origin::new(origin_kind);
    record.provider_session_id = Some(PROVIDER_SESSION.to_string());
    edit(&mut record);
    record
}

/// Every session shape a restart meets, with the owner that recovers it, if any.
fn categories() -> Vec<(&'static str, SessionRecord)> {
    vec![
        ("free-standing interactive", record_of(UI_KIND, |_| {})),
        (
            "native run stage",
            record_of(RUN_KIND, |record| {
                record.auto_close = true;
                record.origin.r#ref = Some("run-1".to_string());
            }),
        ),
        (
            "flow step",
            record_of(FLOW_KIND, |record| {
                record.engine = ENGINE_V7.to_string();
                record.template_id = Some("ticket-flow".to_string());
                record.auto_close = true;
            }),
        ),
        (
            "automation",
            record_of(CRON_KIND, |record| {
                record.auto_close = true;
                record.automation_id = Some("automation-1".to_string());
                record.automation_run_id = Some("automation-run-1".to_string());
            }),
        ),
        (
            "automation started from the viewer",
            record_of(UI_KIND, |record| {
                record.automation_id = Some("automation-1".to_string());
                record.automation_run_id = Some("automation-run-1".to_string());
            }),
        ),
        (
            "pr-fix",
            record_of(PR_FIX_KIND, |record| record.auto_close = true),
        ),
        (
            "headless one-shot",
            record_of(API_KIND, |record| {
                record.headless = true;
                record.auto_close = true;
            }),
        ),
        (
            "interactive without provider session",
            record_of(UI_KIND, |record| record.provider_session_id = None),
        ),
    ]
}

fn state_of(workspace: &TempWorkspace) -> PathBuf {
    workspace.child(STATE)
}

fn load(workspace: &TempWorkspace) -> Arc<SessionManager> {
    let state = state_of(workspace);
    SessionManager::load_with_runner(
        &state,
        Arc::new(Bus::new()),
        Arc::new(Projects::load(&state)),
        Arc::new(ScriptedProcessRunner::new()),
    )
}

fn live_session(manager: &SessionManager, mut record: SessionRecord, status: SessionStatus) {
    record.status = status;
    crate::session_db::save(&manager.database, &record).unwrap();
    let id = record.id.clone();
    lock(&manager.index).insert(id.clone(), record);
    let live = Arc::new(Live {
        handle: Mutex::new(Some(Arc::new(ExitingControl))),
        events: Mutex::new(crate::models::EventWindow::default()),
        last_turn_error: AtomicBool::new(false),
        workflow_runs: Mutex::new(HashSet::new()),
        workflow_stop: Arc::new(AtomicBool::new(false)),
        permission_requests: Mutex::new(std::collections::VecDeque::new()),
    });
    lock(&manager.live).insert(id, live);
}

/// A restart that finds a live record of any category ends it orphaned, as every owner expects.
#[test]
fn a_boot_orphans_every_live_category() {
    for (name, record) in categories() {
        for status in [
            SessionStatus::Starting,
            SessionStatus::Running,
            SessionStatus::WaitingUser,
            SessionStatus::Cancelling,
        ] {
            let workspace = TempWorkspace::new(TEST_NAME);
            let _environment = EnvGuard::with(&[
                (HOME, Some(workspace.path().to_str().unwrap())),
                (USERPROFILE, Some(workspace.path().to_str().unwrap())),
                (VAULT, Some(OFF)),
            ]);
            let manager = load(&workspace);
            let mut stored = record.clone();
            stored.cwd = workspace.path().display().to_string();
            stored.status = status;
            crate::session_db::save(&manager.database, &stored).unwrap();
            drop(manager);
            let restarted = load(&workspace);
            let reloaded = restarted.get(&record.id).unwrap();
            assert_eq!(
                reloaded.status,
                SessionStatus::Orphaned,
                "{name} {status:?}"
            );
            assert!(reloaded.ended_at.is_some(), "{name} {status:?}");
            assert_eq!(restarted.queue_depth(), 0, "{name} {status:?}");
        }
    }
}

/// A clean shutdown that stops the agent of any category ends it orphaned, journaled once.
#[test]
fn a_clean_shutdown_orphans_every_live_category() {
    for (name, record) in categories() {
        let workspace = TempWorkspace::new(TEST_NAME);
        let _environment = EnvGuard::with(&[
            (HOME, Some(workspace.path().to_str().unwrap())),
            (USERPROFILE, Some(workspace.path().to_str().unwrap())),
            (VAULT, Some(OFF)),
        ]);
        let manager = load(&workspace);
        let mut stored = record.clone();
        stored.cwd = workspace.path().display().to_string();
        live_session(&manager, stored, SessionStatus::Running);
        manager.try_shutdown().unwrap();
        assert_eq!(
            manager.get(&record.id).unwrap().status,
            SessionStatus::Orphaned,
            "{name}"
        );
        drop(manager);
        let restarted = load(&workspace);
        assert_eq!(
            restarted.get(&record.id).unwrap().status,
            SessionStatus::Orphaned,
            "{name}"
        );
        assert_eq!(restarted.queue_depth(), 0, "{name}");
    }
}

/// A session already final stays as it ended across a restart.
#[test]
fn a_boot_leaves_final_sessions_alone() {
    for status in [
        SessionStatus::Done,
        SessionStatus::Failed,
        SessionStatus::Cancelled,
        SessionStatus::Orphaned,
    ] {
        let workspace = TempWorkspace::new(TEST_NAME);
        let manager = load(&workspace);
        let mut record = record_of(UI_KIND, |_| {});
        record.status = status;
        record.ended_at = Some(now_iso());
        crate::session_db::save(&manager.database, &record).unwrap();
        drop(manager);
        let restarted = load(&workspace);
        assert_eq!(restarted.get(&record.id).unwrap().status, status);
        assert_eq!(restarted.queue_depth(), 0);
    }
}

/// The `resumed` flag rides the record through the machine and the database; a second restart orphans.
#[test]
fn the_resumed_flag_is_kept_on_the_record_and_blocks_a_second_resume() {
    let workspace = TempWorkspace::new(TEST_NAME);
    let manager = load(&workspace);
    let mut record = record_of(UI_KIND, |_| {});
    record.status = SessionStatus::Running;
    let restarted = SessionEvent::DaemonRestarted { resumable: true };
    apply_machine(&mut record, restarted).unwrap();
    assert_eq!(record.status, SessionStatus::Queued);
    assert!(record.resumed);
    assert!(record.ended_at.is_none());
    crate::session_db::save(&manager.database, &record).unwrap();
    let mut stored = crate::session_db::get(&manager.database, &record.id).unwrap();
    assert!(stored.resumed);
    assert_eq!(serde_json::to_value(&stored).unwrap()["resumed"], true);
    for event in [SessionEvent::Launch, SessionEvent::Started] {
        apply_machine(&mut stored, event).unwrap();
        assert!(stored.resumed);
    }
    apply_machine(&mut stored, restarted).unwrap();
    assert_eq!(stored.status, SessionStatus::Orphaned);
}

/// An ordinary record serializes no `resumed` key.
#[test]
fn a_record_that_was_never_resumed_has_no_resumed_key() {
    let record = record_of(UI_KIND, |_| {});
    assert!(serde_json::to_value(&record)
        .unwrap()
        .get("resumed")
        .is_none());
}

fn project_in(workspace: &TempWorkspace, manager: &SessionManager) -> String {
    let directory = workspace.child("project");
    std::fs::create_dir_all(&directory).unwrap();
    manager.projects.add(directory.to_str().unwrap()).id
}

/// A clean stop leaves only the free-standing category queued; every owned one still ends orphaned,
/// even with a stored request and a resumable provider session.
#[test]
fn a_clean_shutdown_requeues_only_the_free_standing_category() {
    for (name, record) in categories() {
        let workspace = TempWorkspace::new(TEST_NAME);
        let _environment = EnvGuard::with(&[
            (HOME, Some(workspace.path().to_str().unwrap())),
            (USERPROFILE, Some(workspace.path().to_str().unwrap())),
            (VAULT, Some(OFF)),
        ]);
        let manager = load(&workspace);
        let mut stored = record.clone();
        stored.cwd = workspace.path().display().to_string();
        stored.project_id = project_in(&workspace, &manager);
        live_session(&manager, stored, SessionStatus::Running);
        let request = StartRequest {
            project_id: record.project_id.clone(),
            ..StartRequest::default()
        };
        crate::session_db::save_launch_request(
            &manager.database,
            &record.id,
            &serde_json::to_value(request).unwrap(),
        )
        .unwrap();
        manager.try_shutdown().unwrap();
        let expected = if name == "free-standing interactive" {
            SessionStatus::Queued
        } else {
            SessionStatus::Orphaned
        };
        let ended = manager.get(&record.id).unwrap();
        assert_eq!(ended.status, expected, "{name}");
        assert_eq!(ended.resumed, expected == SessionStatus::Queued, "{name}");
        assert_eq!(
            ended.ended_at.is_none(),
            expected == SessionStatus::Queued,
            "{name}"
        );
        drop(manager);
        let restarted = load(&workspace);
        let reloaded = restarted.get(&record.id).unwrap();
        assert_eq!(reloaded.status, expected, "{name}");
        assert_eq!(
            restarted.queue_depth(),
            usize::from(expected == SessionStatus::Queued),
            "{name}"
        );
    }
}

/// A session found live at a boot with no clean stop before it is orphaned, whatever else qualifies:
/// nothing proves its agent process is gone.
#[test]
fn a_boot_after_a_crash_orphans_a_session_that_would_have_resumed() {
    let workspace = TempWorkspace::new(TEST_NAME);
    let _environment = EnvGuard::with(&[
        (HOME, Some(workspace.path().to_str().unwrap())),
        (USERPROFILE, Some(workspace.path().to_str().unwrap())),
        (VAULT, Some(OFF)),
    ]);
    let manager = load(&workspace);
    let mut record = record_of(UI_KIND, |_| {});
    record.cwd = workspace.path().display().to_string();
    record.project_id = project_in(&workspace, &manager);
    record.status = SessionStatus::Running;
    crate::session_db::save(&manager.database, &record).unwrap();
    let request = StartRequest {
        project_id: record.project_id.clone(),
        ..StartRequest::default()
    };
    crate::session_db::save_launch_request(
        &manager.database,
        &record.id,
        &serde_json::to_value(request).unwrap(),
    )
    .unwrap();
    assert!(crate::session_resume::relaunch_request(
        &manager.database,
        &lock(&manager.providers),
        &manager.projects,
        &record
    )
    .is_some());
    drop(manager);
    let restarted = load(&workspace);
    assert_eq!(
        restarted.get(&record.id).unwrap().status,
        SessionStatus::Orphaned
    );
    assert_eq!(restarted.queue_depth(), 0);
}
