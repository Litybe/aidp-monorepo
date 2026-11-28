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
    assert_eq!(
        journal,
        vec![(
            SessionStatus::Running.as_str().to_string(),
            EXITED_TAG.to_string(),
            SessionStatus::Done.as_str().to_string()
        )]
    );
}

/// An exit arriving after a cancel leaves the session cancelled.
#[test]
fn exit_after_cancel_keeps_cancelled() {
    let workspace = TempWorkspace::new(TEST_NAME);
    let (manager, id) = manager_with_session(&workspace);
    let moved = manager.transition(&id, SessionEvent::Cancel, |_| {});
    assert_eq!(
        moved,
        Some(Ok(vec![
            SessionEffect::KillAgent,
            SessionEffect::NotifyEnded(SessionStatus::Cancelled)
        ]))
    );
    let exit = SessionEvent::Exited { success: true };
    assert_eq!(
        manager.transition(&id, exit, |_| {}),
        Some(Err(SessionReject::Terminal))
    );
    assert_eq!(status_of(&manager, &id), SessionStatus::Cancelled);
    let journal = crate::session_db::transitions_of(&manager.database, &id);
    assert_eq!(
        journal,
        vec![(
            SessionStatus::Running.as_str().to_string(),
            CANCEL_TAG.to_string(),
            SessionStatus::Cancelled.as_str().to_string()
        )]
    );
    assert!(manager.snapshot(&id).unwrap().ended_at.is_some());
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
