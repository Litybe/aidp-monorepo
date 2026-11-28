use super::*;
use aidp_core::process_runner::ScriptedProcessRunner;
use aidp_testkit::TempWorkspace;

const RECORD: &str = include_str!("../fixtures/claude_permissions/session.json");
const TEST_NAME: &str = "session-transition";
const STATE: &str = "state";
const CANCEL_TAG: &str = "cancel";
const EXITED_TAG: &str = "exited";

fn manager_with_session(workspace: &TempWorkspace) -> (Arc<SessionManager>, String) {
    let state = workspace.child(STATE);
    let projects = Arc::new(Projects::load(&state));
    let manager = SessionManager::load_with_runner(
        &state,
        Arc::new(Bus::new()),
        projects,
        Arc::new(ScriptedProcessRunner::new()),
    );
    let record: SessionRecord = serde_json::from_str(RECORD).unwrap();
    let id = record.id.clone();
    lock(&manager.index).insert(id.clone(), record);
    (manager, id)
}

fn status_of(manager: &SessionManager, id: &str) -> SessionStatus {
    manager.snapshot(id).unwrap().status
}

/// A cancel arriving after the session finished leaves it done and journals only the exit.
#[test]
fn cancel_after_done_is_rejected_and_keeps_done() {
    let workspace = TempWorkspace::new(TEST_NAME);
    let (manager, id) = manager_with_session(&workspace);
    let exit = SessionEvent::Exited { success: true };
    assert!(matches!(manager.transition(&id, exit, |_| {}), Some(Ok(_))));
    let rejected = manager.transition(&id, SessionEvent::Cancel, |_| {});
    assert_eq!(rejected, Some(Err(SessionReject::Terminal)));
    assert_eq!(status_of(&manager, &id), SessionStatus::Done);
    let journal = crate::session_db::transitions_of(&manager.database, &id);
    assert_eq!(journal, vec![(None, EXITED_TAG, SessionStatus::Done)]);
}

/// A cancel keeps the session cancelling until the agent exits, then it ends cancelled.
#[test]
fn cancel_then_exit_journals_cancelling_then_cancelled() {
    let workspace = TempWorkspace::new(TEST_NAME);
    let (manager, id) = manager_with_session(&workspace);
    let moved = manager.transition(&id, SessionEvent::Cancel, |_| {});
    assert_eq!(moved, Some(Ok(vec![SessionEffect::KillAgent])));
    assert_eq!(status_of(&manager, &id), SessionStatus::Cancelling);
    assert!(manager.snapshot(&id).unwrap().ended_at.is_none());
    let exit = SessionEvent::Exited { success: true };
    assert!(matches!(manager.transition(&id, exit, |_| {}), Some(Ok(_))));
    assert_eq!(status_of(&manager, &id), SessionStatus::Cancelled);
    let journal = crate::session_db::transitions_of(&manager.database, &id);
    assert_eq!(
        journal,
        vec![
            (None, CANCEL_TAG, SessionStatus::Cancelling),
            (
                Some(SessionStatus::Cancelling),
                EXITED_TAG,
                SessionStatus::Cancelled
            )
        ]
    );
    assert!(manager.snapshot(&id).unwrap().ended_at.is_some());
}

/// A cancel on a session with no agent handle ends it cancelled at once.
#[test]
fn cancel_without_live_agent_ends_cancelled() {
    let workspace = TempWorkspace::new(TEST_NAME);
    let (manager, id) = manager_with_session(&workspace);
    let live = Arc::new(Live {
        stdin: Mutex::new(None),
        handle: Mutex::new(None),
        events: Mutex::new(crate::models::EventWindow::default()),
        last_turn_error: AtomicBool::new(false),
        workflow_tool_uses: Mutex::new(HashSet::new()),
        workflow_runs: Mutex::new(HashSet::new()),
        workflow_stop: Arc::new(AtomicBool::new(false)),
        permission_requests: Mutex::new(std::collections::VecDeque::new()),
    });
    lock(&manager.live).insert(id.clone(), live);
    manager.cancel(&id).unwrap();
    assert_eq!(status_of(&manager, &id), SessionStatus::Cancelled);
}

/// A cancel after the session finished keeps it done and journals no new row.
#[test]
fn cancel_after_finish_keeps_done_without_new_journal_row() {
    let workspace = TempWorkspace::new(TEST_NAME);
    let (manager, id) = manager_with_session(&workspace);
    let live = Arc::new(Live {
        stdin: Mutex::new(None),
        handle: Mutex::new(None),
        events: Mutex::new(crate::models::EventWindow::default()),
        last_turn_error: AtomicBool::new(false),
        workflow_tool_uses: Mutex::new(HashSet::new()),
        workflow_runs: Mutex::new(HashSet::new()),
        workflow_stop: Arc::new(AtomicBool::new(false)),
        permission_requests: Mutex::new(std::collections::VecDeque::new()),
    });
    lock(&manager.live).insert(id.clone(), live.clone());
    manager.finish(&id, &live, Some(0));
    assert_eq!(status_of(&manager, &id), SessionStatus::Done);
    let before = crate::session_db::transitions_of(&manager.database, &id);
    lock(&manager.live).insert(id.clone(), live);
    manager.cancel(&id).unwrap();
    assert_eq!(status_of(&manager, &id), SessionStatus::Done);
    assert_eq!(
        crate::session_db::transitions_of(&manager.database, &id),
        before
    );
}

/// A transition on an unknown session reports no session and journals nothing.
#[test]
fn transition_of_unknown_session_is_none() {
    let workspace = TempWorkspace::new(TEST_NAME);
    let (manager, _) = manager_with_session(&workspace);
    assert_eq!(
        manager.transition("missing", SessionEvent::Cancel, |_| {}),
        None
    );
}

/// An update that changes nothing performs no write; one that changes a field does.
#[test]
fn update_writes_only_when_the_record_changed() {
    let workspace = TempWorkspace::new(TEST_NAME);
    let (manager, id) = manager_with_session(&workspace);
    let record = manager.snapshot(&id).unwrap();
    crate::session_db::save(&manager.database, &record).unwrap();
    let (_, writes) = manager.database.io_counts();
    manager.update(&id, |_| {});
    assert_eq!(manager.database.io_counts().1, writes);
    manager.update(&id, |record| record.unread = !record.unread);
    assert_eq!(manager.database.io_counts().1, writes + 1);
}
