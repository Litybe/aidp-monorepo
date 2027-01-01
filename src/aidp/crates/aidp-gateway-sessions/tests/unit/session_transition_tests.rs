use super::*;
use aidp_core::process_runner::ScriptedProcessRunner;
use aidp_gateway_base::models::pending_question::PendingQuestion;
use aidp_testkit::temp_workspace::TempWorkspace;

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
    lock(&manager.index).insert(id.clone(), Arc::new(record));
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
        held: Mutex::default(),
        open_subagents: Mutex::default(),
        handle: Mutex::new(None),
        events: Mutex::new(crate::models::event_window::EventWindow::default()),
        log: Mutex::new(crate::models::event_log::EventLog::new(
            std::path::PathBuf::new(),
        )),
        last_turn_error: AtomicBool::new(false),
        provider_error: Mutex::new(None),
        workflow_runs: Mutex::new(HashSet::new()),
        workflow_stop: Arc::new(AtomicBool::new(false)),
        image_paths: Default::default(),
        message_text: Default::default(),
        permission_requests: Mutex::new(std::collections::VecDeque::new()),
        question_queue: Default::default(),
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
        held: Mutex::default(),
        open_subagents: Mutex::default(),
        handle: Mutex::new(None),
        events: Mutex::new(crate::models::event_window::EventWindow::default()),
        log: Mutex::new(crate::models::event_log::EventLog::new(
            std::path::PathBuf::new(),
        )),
        last_turn_error: AtomicBool::new(false),
        provider_error: Mutex::new(None),
        workflow_runs: Mutex::new(HashSet::new()),
        workflow_stop: Arc::new(AtomicBool::new(false)),
        image_paths: Default::default(),
        message_text: Default::default(),
        permission_requests: Mutex::new(std::collections::VecDeque::new()),
        question_queue: Default::default(),
    });
    lock(&manager.live).insert(id.clone(), live.clone());
    manager.finish(&id, &live, Some(0), false);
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

/// An agent killed or failing once shutdown began ends the session orphaned.
#[test]
fn an_exit_during_shutdown_orphans_the_session() {
    let workspace = TempWorkspace::new(TEST_NAME);
    let (manager, id) = manager_with_session(&workspace);
    let live = Arc::new(Live {
        held: Mutex::default(),
        open_subagents: Mutex::default(),
        handle: Mutex::new(None),
        events: Mutex::new(crate::models::event_window::EventWindow::default()),
        log: Mutex::new(crate::models::event_log::EventLog::new(
            std::path::PathBuf::new(),
        )),
        last_turn_error: AtomicBool::new(false),
        provider_error: Mutex::new(None),
        workflow_runs: Mutex::new(HashSet::new()),
        workflow_stop: Arc::new(AtomicBool::new(false)),
        image_paths: Default::default(),
        message_text: Default::default(),
        permission_requests: Mutex::new(std::collections::VecDeque::new()),
        question_queue: Default::default(),
    });
    lock(&manager.live).insert(id.clone(), live.clone());
    manager.shutting_down.store(true, Ordering::SeqCst);
    manager.finish(&id, &live, Some(1), false);
    assert_eq!(status_of(&manager, &id), SessionStatus::Orphaned);
}

/// An agent that succeeds on its own while shutdown began keeps its done result and journals the exit.
#[test]
fn a_successful_exit_during_shutdown_stays_done() {
    let workspace = TempWorkspace::new(TEST_NAME);
    let (manager, id) = manager_with_session(&workspace);
    let live = Arc::new(Live {
        held: Mutex::default(),
        open_subagents: Mutex::default(),
        handle: Mutex::new(None),
        events: Mutex::new(crate::models::event_window::EventWindow::default()),
        log: Mutex::new(crate::models::event_log::EventLog::new(
            std::path::PathBuf::new(),
        )),
        last_turn_error: AtomicBool::new(false),
        provider_error: Mutex::new(None),
        workflow_runs: Mutex::new(HashSet::new()),
        workflow_stop: Arc::new(AtomicBool::new(false)),
        image_paths: Default::default(),
        message_text: Default::default(),
        permission_requests: Mutex::new(std::collections::VecDeque::new()),
        question_queue: Default::default(),
    });
    lock(&manager.live).insert(id.clone(), live.clone());
    manager.shutting_down.store(true, Ordering::SeqCst);
    manager.finish(&id, &live, Some(0), false);
    assert_eq!(status_of(&manager, &id), SessionStatus::Done);
    let journal = crate::session_db::transitions_of(&manager.database, &id);
    assert_eq!(journal, vec![(None, EXITED_TAG, SessionStatus::Done)]);
}

/// A cancelled agent that exits 0 during shutdown was killed by it, so the session is orphaned.
#[test]
fn a_cancelled_exit_during_shutdown_orphans_even_with_code_zero() {
    let workspace = TempWorkspace::new(TEST_NAME);
    let (manager, id) = manager_with_session(&workspace);
    let live = Arc::new(Live {
        held: Mutex::default(),
        open_subagents: Mutex::default(),
        handle: Mutex::new(None),
        events: Mutex::new(crate::models::event_window::EventWindow::default()),
        log: Mutex::new(crate::models::event_log::EventLog::new(
            std::path::PathBuf::new(),
        )),
        last_turn_error: AtomicBool::new(false),
        provider_error: Mutex::new(None),
        workflow_runs: Mutex::new(HashSet::new()),
        workflow_stop: Arc::new(AtomicBool::new(false)),
        image_paths: Default::default(),
        message_text: Default::default(),
        permission_requests: Mutex::new(std::collections::VecDeque::new()),
        question_queue: Default::default(),
    });
    lock(&manager.live).insert(id.clone(), live.clone());
    manager.shutting_down.store(true, Ordering::SeqCst);
    manager.finish(&id, &live, Some(0), true);
    assert_eq!(status_of(&manager, &id), SessionStatus::Orphaned);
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

const ASKED_TAG: &str = "question_asked";
const ANSWERED_TAG: &str = "question_answered";
const QUESTION_TOOL_USE_ID: &str = "tool-1";

fn question() -> PendingQuestion {
    PendingQuestion {
        tool_use_id: QUESTION_TOOL_USE_ID.to_string(),
        questions: json!([]),
        permission_request_id: None,
        control_request_id: None,
    }
}

fn assert_invariant(manager: &SessionManager, id: &str) {
    let record = manager.snapshot(id).unwrap();
    assert_eq!(
        record.status == SessionStatus::WaitingUser,
        record.pending_question.is_some()
    );
}

fn journal_of(manager: &SessionManager, id: &str) -> Vec<(&'static str, SessionStatus)> {
    crate::session_db::transitions_of(&manager.database, id)
        .into_iter()
        .map(|(_, tag, status)| (tag, status))
        .collect()
}

fn idle_live() -> Arc<Live> {
    Arc::new(Live {
        held: Mutex::default(),
        open_subagents: Mutex::default(),
        handle: Mutex::new(None),
        events: Mutex::new(crate::models::event_window::EventWindow::default()),
        log: Mutex::new(crate::models::event_log::EventLog::new(
            std::path::PathBuf::new(),
        )),
        last_turn_error: AtomicBool::new(false),
        provider_error: Mutex::new(None),
        workflow_runs: Mutex::new(HashSet::new()),
        workflow_stop: Arc::new(AtomicBool::new(false)),
        image_paths: Default::default(),
        message_text: Default::default(),
        permission_requests: Mutex::new(std::collections::VecDeque::new()),
        question_queue: Default::default(),
    })
}

/// A question moves running to waiting_user, a second one keeps it unjournaled, an answer moves back.
#[test]
fn question_and_answer_move_between_running_and_waiting_user() {
    let workspace = TempWorkspace::new(TEST_NAME);
    let (manager, id) = manager_with_session(&workspace);
    assert!(manager.ask_question(&id, question()));
    assert_eq!(status_of(&manager, &id), SessionStatus::WaitingUser);
    assert_invariant(&manager, &id);
    assert!(manager.ask_question(&id, question()));
    assert_eq!(status_of(&manager, &id), SessionStatus::WaitingUser);
    manager.clear_question(&id);
    assert_eq!(status_of(&manager, &id), SessionStatus::Running);
    assert_invariant(&manager, &id);
    assert_eq!(
        journal_of(&manager, &id),
        vec![
            (ASKED_TAG, SessionStatus::WaitingUser),
            (ANSWERED_TAG, SessionStatus::Running),
        ]
    );
}

/// An exit while waiting ends the session with no pending question.
#[test]
fn exit_while_waiting_ends_without_pending_question() {
    let workspace = TempWorkspace::new(TEST_NAME);
    let (manager, id) = manager_with_session(&workspace);
    let live = idle_live();
    lock(&manager.live).insert(id.clone(), live.clone());
    assert!(manager.ask_question(&id, question()));
    manager.finish(&id, &live, Some(0), false);
    assert_eq!(status_of(&manager, &id), SessionStatus::Done);
    assert_invariant(&manager, &id);
}

/// A turn end idles the session, a message wakes it, a question and an exit work from idle.
#[test]
fn turn_end_idles_and_a_message_wakes_the_session() {
    let workspace = TempWorkspace::new(TEST_NAME);
    let (manager, id) = manager_with_session(&workspace);
    let live = idle_live();
    lock(&manager.live).insert(id.clone(), live.clone());
    manager.transition_best_effort(&id, SessionEvent::TurnEnded, |_| {});
    assert_eq!(status_of(&manager, &id), SessionStatus::Idle);
    manager.transition_best_effort(&id, SessionEvent::MessageSent, |_| {});
    assert_eq!(status_of(&manager, &id), SessionStatus::Running);
    manager.transition_best_effort(&id, SessionEvent::TurnEnded, |_| {});
    assert!(manager.ask_question(&id, question()));
    assert_eq!(status_of(&manager, &id), SessionStatus::WaitingUser);
    manager.clear_question(&id);
    manager.transition_best_effort(&id, SessionEvent::TurnEnded, |_| {});
    manager.finish(&id, &live, Some(0), false);
    assert_eq!(status_of(&manager, &id), SessionStatus::Done);
}

/// A cancel while waiting goes cancelling then cancelled; a question while cancelling is refused.
#[test]
fn cancel_while_waiting_goes_cancelling_then_cancelled() {
    let workspace = TempWorkspace::new(TEST_NAME);
    let (manager, id) = manager_with_session(&workspace);
    assert!(manager.ask_question(&id, question()));
    let moved = manager.transition(&id, SessionEvent::Cancel, |_| {});
    assert_eq!(moved, Some(Ok(vec![SessionEffect::KillAgent])));
    assert_eq!(status_of(&manager, &id), SessionStatus::Cancelling);
    manager.clear_question(&id);
    assert!(!manager.ask_question(&id, question()));
    assert!(manager.snapshot(&id).unwrap().pending_question.is_none());
    let exit = SessionEvent::Exited { success: true };
    assert!(matches!(manager.transition(&id, exit, |_| {}), Some(Ok(_))));
    assert_eq!(status_of(&manager, &id), SessionStatus::Cancelled);
    assert_invariant(&manager, &id);
}

/// A persisted waiting_user session is orphaned by the next boot.
#[test]
fn boot_orphans_a_waiting_user_session() {
    let workspace = TempWorkspace::new(TEST_NAME);
    let (manager, id) = manager_with_session(&workspace);
    assert!(manager.ask_question(&id, question()));
    drop(manager);
    let state = workspace.child(STATE);
    let projects = Arc::new(Projects::load(&state));
    let reloaded = SessionManager::load_with_runner(
        &state,
        Arc::new(Bus::new()),
        projects,
        Arc::new(ScriptedProcessRunner::new()),
    );
    assert_eq!(status_of(&reloaded, &id), SessionStatus::Orphaned);
}

/// A save whose status did not move keeps the record change and journals nothing.
#[test]
fn an_unmoved_status_saves_the_record_without_a_journal_row() {
    let workspace = TempWorkspace::new(TEST_NAME);
    let (manager, id) = manager_with_session(&workspace);
    let mut record = SessionRecord::clone(lock(&manager.index).get(&id).unwrap());
    record.last_text = Some("changed".to_string());
    let event = SessionEvent::QuestionAsked;
    crate::session_db::save_transition(&manager.database, &record, record.status, event).unwrap();
    assert_eq!(
        crate::session_db::get(&manager.database, &id)
            .unwrap()
            .last_text,
        record.last_text
    );
    assert!(crate::session_db::transitions_of(&manager.database, &id).is_empty());
}

/// Concurrent transitions of one id serialize: one wins, the others see the final state, no lock leaks.
#[test]
fn concurrent_transitions_of_one_id_apply_once_and_release_the_lock() {
    let workspace = TempWorkspace::new(TEST_NAME);
    let (manager, id) = manager_with_session(&workspace);
    let exit = SessionEvent::Exited { success: true };
    let applied: usize = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..8)
            .map(|_| scope.spawn(|| matches!(manager.transition(&id, exit, |_| {}), Some(Ok(_)))))
            .collect();
        workers
            .into_iter()
            .map(|worker| usize::from(worker.join().unwrap()))
            .sum()
    });
    assert_eq!(applied, 1);
    assert_eq!(status_of(&manager, &id), SessionStatus::Done);
    assert!(lock(&manager.id_locks).is_empty());
}
