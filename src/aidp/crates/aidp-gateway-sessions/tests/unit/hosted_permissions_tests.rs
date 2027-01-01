use super::*;
use crate::models::constants::hosted_permission;
use crate::models::hosted_permission_wording::HostedPermissionWording;
use aidp_agents::models::agent_handle::AgentHandle;
use aidp_core::process_runner::ScriptedProcessRunner;
use aidp_gateway_base::models::pending_question::PendingQuestion;
use aidp_provider_claude::models::claude_control::ClaudeControl;
use aidp_provider_claude::models::question_cell::QuestionCell;
use aidp_testkit::recording_writer::RecordingWriter;
use aidp_testkit::temp_workspace::TempWorkspace;
use aidp_testkit::wait::holds_within;

const PROVIDER_LABEL: &str = "Claude";
const RECORD: &str = include_str!("../fixtures/claude_permissions/session.json");
const REQUEST: &str =
    include_str!("../../../aidp-provider-claude/tests/fixtures/claude_permissions/request.json");
const REPLY: &str = include_str!("../fixtures/claude_permissions/reply.json");
const EXIT_WAIT_SECONDS: u64 = 5;
const TEST_NAME: &str = "hosted-claude-permissions";
const HOME_ENV: &str = "HOME";
const USERPROFILE_ENV: &str = "USERPROFILE";
const VAULT_ENV: &str = "AIDP_VAULT";
const VAULT_DISABLED: &str = "off";
const STATE_DIR: &str = "state";
const REQUEST_ID: &str = "permission-one";
const NEXT_REQUEST_ID: &str = "permission-two";
const TOOL_NAME: &str = "Bash";
const REQUEST_FIELD: &str = "request";
const INPUT_FIELD: &str = "input";
const ANSWERS_FIELD: &str = "answers";
const ANSWER_FIELD: &str = "answer";
const RESPONSE_FIELD: &str = "response";
const REQUEST_ID_FIELD: &str = "request_id";
const UPDATED_INPUT_FIELD: &str = "updatedInput";
const BEHAVIOR_FIELD: &str = "behavior";
const ALLOW_BEHAVIOR: &str = "allow";
const DENY_BEHAVIOR: &str = "deny";

#[test]
fn hosted_approvals_are_serialized_and_invalid_answers_leave_session_usable() {
    let workspace = TempWorkspace::new(TEST_NAME);
    let _environment = aidp_testkit::env_guard::EnvGuard::with(&[
        (HOME_ENV, Some(workspace.path().to_str().unwrap())),
        (USERPROFILE_ENV, Some(workspace.path().to_str().unwrap())),
        (VAULT_ENV, Some(VAULT_DISABLED)),
    ]);
    let state = workspace.child(STATE_DIR);
    let projects = Arc::new(crate::projects::Projects::load(&state));
    let manager = SessionManager::load_with_runner(
        &state,
        Arc::new(Bus::new()),
        projects,
        Arc::new(ScriptedProcessRunner::new()),
    );
    let mut record: SessionRecord = serde_json::from_str(RECORD).unwrap();
    record.cwd = workspace.path().to_string_lossy().to_string();
    let session_id = record.id.clone();
    lock(&manager.index).insert(session_id.clone(), Arc::new(record));
    let input = serde_json::from_str::<Value>(REQUEST).unwrap()[REQUEST_FIELD][INPUT_FIELD].clone();
    let writer = RecordingWriter::default();
    let (_, receiver) = std::sync::mpsc::channel();
    let control = ClaudeControl {
        child: Arc::new(Mutex::new(None)),
        stdin: Arc::new(Mutex::new(Some(Box::new(writer.clone())))),
        cancelled: Arc::new(AtomicBool::new(false)),
        exit: Arc::default(),
        permissions: Arc::new(Mutex::new(BTreeMap::from([
            (REQUEST_ID.to_string(), input.clone()),
            (NEXT_REQUEST_ID.to_string(), input.clone()),
        ]))),
        questions: Arc::default(),
    };
    let live = Arc::new(Live {
        held: Mutex::default(),
        open_subagents: Mutex::default(),
        handle: Mutex::new(Some(
            AgentHandle::new(receiver, Box::new(control)).split().1,
        )),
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
    lock(&manager.live).insert(session_id.clone(), live.clone());
    for request_id in [REQUEST_ID, NEXT_REQUEST_ID] {
        manager.queue_permission_request(
            &session_id,
            &live,
            request_id.to_string(),
            TOOL_NAME.to_string(),
            input.clone(),
        );
    }
    let pending = manager.get(&session_id).unwrap().pending_question.unwrap();
    assert_eq!(pending.permission_request_id.as_deref(), Some(REQUEST_ID));
    assert_eq!(lock(&live.permission_requests).len(), 2);
    let announced = manager
        .bus
        .recent(usize::MAX, 0)
        .into_iter()
        .find(|event| event["type"] == "session.question")
        .unwrap();
    assert_eq!(
        announced["data"]["questions"],
        serde_json::json!([HostedPermissionWording::new(PROVIDER_LABEL).question()])
    );
    let mut invalid: Value = serde_json::from_str(REPLY).unwrap();
    invalid[ANSWERS_FIELD].as_object_mut().unwrap().clear();
    assert_eq!(
        manager
            .reply(&session_id, &invalid)
            .unwrap_err()
            .to_string(),
        AgentError::Config(HostedPermissionWording::new(PROVIDER_LABEL).invalid_answer())
            .to_string()
    );
    assert!(writer.0.lock().unwrap().is_empty());
    assert_eq!(
        manager
            .get(&session_id)
            .unwrap()
            .pending_question
            .unwrap()
            .permission_request_id
            .as_deref(),
        Some(REQUEST_ID)
    );
    let mut bound_reply: Value = serde_json::from_str(REPLY).unwrap();
    bound_reply[crate::models::constants::question_reply::TOOL_USE_ID] = REQUEST_ID.into();
    manager.reply(&session_id, &bound_reply).unwrap();
    assert_eq!(
        manager
            .get(&session_id)
            .unwrap()
            .pending_question
            .unwrap()
            .permission_request_id
            .as_deref(),
        Some(NEXT_REQUEST_ID)
    );
    assert_eq!(
        manager
            .reply(&session_id, &bound_reply)
            .unwrap_err()
            .to_string(),
        AgentError::Config(crate::models::constants::question_reply::STALE_QUESTION.to_string())
            .to_string()
    );
    assert_eq!(lock(&live.permission_requests).len(), 1);
    assert_eq!(
        manager
            .get(&session_id)
            .unwrap()
            .pending_question
            .unwrap()
            .permission_request_id
            .as_deref(),
        Some(NEXT_REQUEST_ID)
    );
    let mut deny: Value = serde_json::from_str(REPLY).unwrap();
    deny[ANSWERS_FIELD][HostedPermissionWording::new(PROVIDER_LABEL).question()][ANSWER_FIELD] =
        hosted_permission::DENY.into();
    manager.reply(&session_id, &deny).unwrap();
    assert!(manager.get(&session_id).unwrap().pending_question.is_none());
    assert!(manager.reply(&session_id, &deny).is_err());
    assert!(manager.is_running(&session_id));
    let bytes = writer.0.lock().unwrap();
    let messages: Vec<Value> = std::str::from_utf8(&bytes)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(messages.len(), 2);
    assert_eq!(messages[0][RESPONSE_FIELD][REQUEST_ID_FIELD], REQUEST_ID);
    assert_eq!(
        messages[0][RESPONSE_FIELD][RESPONSE_FIELD][BEHAVIOR_FIELD],
        ALLOW_BEHAVIOR
    );
    assert_eq!(
        messages[0][RESPONSE_FIELD][RESPONSE_FIELD][UPDATED_INPUT_FIELD],
        input
    );
    assert_eq!(
        messages[1][RESPONSE_FIELD][REQUEST_ID_FIELD],
        NEXT_REQUEST_ID
    );
    assert_eq!(
        messages[1][RESPONSE_FIELD][RESPONSE_FIELD][BEHAVIOR_FIELD],
        DENY_BEHAVIOR
    );
    assert!(messages[1][RESPONSE_FIELD][RESPONSE_FIELD]
        .get(UPDATED_INPUT_FIELD)
        .is_none());
}

const ASK_STREAM: &str = include_str!("../fixtures/claude_ask_user_question/stream.jsonl");
const ASK_REQUEST_ID: &str = "a47c8cda-f0b7-4b32-96a2-21f57e1140ad";
const ASK_QUESTION: &str = "Which colour, red or blue?";

const ASK_MULTI: &str = include_str!("../fixtures/claude_ask_user_question/multi.jsonl");
const MULTI_COLOUR: &str = "Which colour: red or blue?";
const MULTI_FRUITS: &str = "Which fruits: apple, pear, plum?";

/// Feeds the captured `stream` lines, replies with `reply`, returns the pending question and the
/// line written on stdin.
fn ask_and_reply(stream: &str, reply: Value) -> (PendingQuestion, Value) {
    let workspace = TempWorkspace::new(TEST_NAME);
    let _environment = aidp_testkit::env_guard::EnvGuard::with(&[
        (HOME_ENV, Some(workspace.path().to_str().unwrap())),
        (USERPROFILE_ENV, Some(workspace.path().to_str().unwrap())),
        (VAULT_ENV, Some(VAULT_DISABLED)),
    ]);
    let state = workspace.child(STATE_DIR);
    let projects = Arc::new(crate::projects::Projects::load(&state));
    let manager = Arc::new(SessionManager::load_with_runner(
        &state,
        Arc::new(Bus::new()),
        projects,
        Arc::new(ScriptedProcessRunner::new()),
    ));
    let mut record: SessionRecord = serde_json::from_str(RECORD).unwrap();
    record.cwd = workspace.path().to_string_lossy().to_string();
    let session_id = record.id.clone();
    lock(&manager.index).insert(session_id.clone(), Arc::new(record));
    let writer = RecordingWriter::default();
    let questions = QuestionCell::default();
    let (_, receiver) = std::sync::mpsc::channel();
    let control = ClaudeControl {
        child: Arc::new(Mutex::new(None)),
        stdin: Arc::new(Mutex::new(Some(Box::new(writer.clone())))),
        cancelled: Arc::new(AtomicBool::new(false)),
        exit: Arc::default(),
        permissions: Arc::new(Mutex::new(BTreeMap::new())),
        questions: questions.clone(),
    };
    let live = Arc::new(Live {
        held: Mutex::default(),
        open_subagents: Mutex::default(),
        handle: Mutex::new(Some(
            AgentHandle::new(receiver, Box::new(control)).split().1,
        )),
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
    lock(&manager.live).insert(session_id.clone(), live.clone());
    let mut normalizer =
        aidp_provider_claude::models::claude_stream_normalizer::ClaudeStreamNormalizer::with_questions(questions);
    for line in stream.lines() {
        for event in normalizer.events_for_line(line) {
            match event {
                AgentEvent::PermissionRequest { id, tool, input } => {
                    manager.queue_permission_request(&session_id, &live, id, tool, input)
                }
                AgentEvent::QuestionRequest { id, questions } => {
                    manager.queue_question_request(&session_id, &live, id, questions)
                }
                other => {
                    manager.apply_agent_event(&session_id, &live, other, None, None);
                }
            }
        }
    }
    let pending = manager.get(&session_id).unwrap().pending_question.unwrap();
    assert!(pending.permission_request_id.is_none());
    assert!(lock(&live.permission_requests).is_empty());
    manager.reply(&session_id, &reply).unwrap();
    assert!(manager.get(&session_id).unwrap().pending_question.is_none());
    let bytes = writer.0.lock().unwrap();
    let sent: Value = serde_json::from_str(std::str::from_utf8(&bytes).unwrap().trim()).unwrap();
    (pending, sent)
}

/// Real `claude -p --permission-prompt-tool stdio` lines: the question is answered by a
/// `control_response` allowing the tool with `updatedInput.answers`.
#[test]
fn ask_user_question_is_answered_through_its_control_response() {
    let reply = serde_json::json!({"answers": {ASK_QUESTION: {"answer": "Blue"}}});
    let (pending, sent) = ask_and_reply(ASK_STREAM, reply);
    assert_eq!(pending.tool_use_id, "toolu_01Bk2br9Cu9mWBWThSs1JZjo");
    assert_eq!(pending.questions[0]["options"][1]["label"], "Blue");
    assert_eq!(sent["type"], "control_response");
    assert_eq!(sent[RESPONSE_FIELD][REQUEST_ID_FIELD], ASK_REQUEST_ID);
    let decision = &sent[RESPONSE_FIELD][RESPONSE_FIELD];
    assert_eq!(decision[BEHAVIOR_FIELD], ALLOW_BEHAVIOR);
    assert_eq!(
        decision[UPDATED_INPUT_FIELD]["answers"][ASK_QUESTION],
        "Blue"
    );
    assert_eq!(
        decision[UPDATED_INPUT_FIELD]["questions"][0]["header"],
        "Colour"
    );
}

/// A two-question batch with a multiSelect: claude takes one string per question, labels joined
/// with ", " (real run: "Apple, Pear"); an array answer is joined the same way.
#[test]
fn multi_question_batches_send_one_string_per_question() {
    for fruits in [
        serde_json::json!(["Apple", "Pear"]),
        serde_json::json!("Apple, Pear"),
    ] {
        let reply = serde_json::json!({"answers": {
            MULTI_COLOUR: {"answer": "Blue"},
            MULTI_FRUITS: {"answer": fruits},
        }});
        let (pending, sent) = ask_and_reply(ASK_MULTI, reply);
        assert_eq!(pending.questions.as_array().unwrap().len(), 2);
        let answers = &sent[RESPONSE_FIELD][RESPONSE_FIELD][UPDATED_INPUT_FIELD]["answers"];
        assert_eq!(answers[MULTI_COLOUR], "Blue");
        assert_eq!(answers[MULTI_FRUITS], "Apple, Pear");
    }
}

#[test]
fn cancellation_and_shutdown_publish_terminal_status_only_after_agent_exit() {
    for shutting_down in [false, true] {
        let workspace = TempWorkspace::new(TEST_NAME);
        let _environment = aidp_testkit::env_guard::EnvGuard::with(&[
            (HOME_ENV, Some(workspace.path().to_str().unwrap())),
            (USERPROFILE_ENV, Some(workspace.path().to_str().unwrap())),
            (VAULT_ENV, Some(VAULT_DISABLED)),
        ]);
        let state = workspace.child(STATE_DIR);
        let projects = Arc::new(crate::projects::Projects::load(&state));
        let manager = SessionManager::load_with_runner(
            &state,
            Arc::new(Bus::new()),
            projects,
            Arc::new(ScriptedProcessRunner::new()),
        );
        let mut record: SessionRecord = serde_json::from_str(RECORD).unwrap();
        record.cwd = workspace.path().to_string_lossy().to_string();
        let session_id = record.id.clone();
        lock(&manager.index).insert(session_id.clone(), Arc::new(record));
        let input =
            serde_json::from_str::<Value>(REQUEST).unwrap()[REQUEST_FIELD][INPUT_FIELD].clone();
        let writer = RecordingWriter::default();
        let (_, receiver) = std::sync::mpsc::channel();
        let control = ClaudeControl {
            child: Arc::new(Mutex::new(None)),
            stdin: Arc::new(Mutex::new(Some(Box::new(writer.clone())))),
            cancelled: Arc::new(AtomicBool::new(false)),
            exit: Arc::default(),
            permissions: Arc::new(Mutex::new(BTreeMap::from([
                (REQUEST_ID.to_string(), input.clone()),
                (NEXT_REQUEST_ID.to_string(), input.clone()),
            ]))),
            questions: Arc::default(),
        };
        let control_cancelled = control.cancelled.clone();
        let control_exit = control.exit.clone();
        let live = Arc::new(Live {
            held: Mutex::default(),
            open_subagents: Mutex::default(),
            handle: Mutex::new(Some(
                AgentHandle::new(receiver, Box::new(control)).split().1,
            )),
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
        let cancelled = control_cancelled;
        let exit = control_exit;
        lock(&manager.live).insert(session_id.clone(), live.clone());

        let manager = Arc::new(manager);
        std::thread::scope(|scope| {
            let worker = scope.spawn(|| {
                if shutting_down {
                    manager.shutdown();
                } else {
                    manager.cancel(&session_id).unwrap();
                }
            });
            holds_within(std::time::Duration::from_secs(EXIT_WAIT_SECONDS), || {
                cancelled.load(Ordering::SeqCst)
            });
            let cancellation_requested = cancelled.load(Ordering::SeqCst);
            let status_before_exit = manager.get(&session_id).unwrap().status;
            *lock(&exit.reason) = Some(aidp_agents::ExitReason::Cancelled);
            exit.ended.notify_all();
            worker.join().unwrap();
            assert!(cancellation_requested);
            assert_eq!(
                status_before_exit,
                if shutting_down {
                    SessionStatus::Running
                } else {
                    SessionStatus::Cancelling
                }
            );
            assert!(!status_before_exit.is_final());
            if !shutting_down {
                assert_eq!(
                    manager.get(&session_id).unwrap().status,
                    SessionStatus::Cancelling
                );
                manager.finish(&session_id, &live, None, false);
            }
        });
        assert_eq!(
            manager.get(&session_id).unwrap().status,
            if shutting_down {
                SessionStatus::Orphaned
            } else {
                SessionStatus::Cancelled
            }
        );
    }
}

/// A running session with a live Claude control, and the folders that keep it alive.
fn running_session() -> (
    TempWorkspace,
    aidp_testkit::env_guard::EnvGuard,
    Arc<SessionManager>,
    String,
    Arc<Live>,
) {
    let workspace = TempWorkspace::new(TEST_NAME);
    let environment = aidp_testkit::env_guard::EnvGuard::with(&[
        (HOME_ENV, Some(workspace.path().to_str().unwrap())),
        (USERPROFILE_ENV, Some(workspace.path().to_str().unwrap())),
        (VAULT_ENV, Some(VAULT_DISABLED)),
    ]);
    let state = workspace.child(STATE_DIR);
    let projects = Arc::new(crate::projects::Projects::load(&state));
    let manager = SessionManager::load_with_runner(
        &state,
        Arc::new(Bus::new()),
        projects,
        Arc::new(ScriptedProcessRunner::new()),
    );
    let mut record: SessionRecord = serde_json::from_str(RECORD).unwrap();
    record.cwd = workspace.path().to_string_lossy().to_string();
    let session_id = record.id.clone();
    lock(&manager.index).insert(session_id.clone(), Arc::new(record));
    let (_, receiver) = std::sync::mpsc::channel();
    let control = ClaudeControl {
        child: Arc::new(Mutex::new(None)),
        stdin: Arc::new(Mutex::new(Some(Box::new(RecordingWriter::default())))),
        cancelled: Arc::new(AtomicBool::new(false)),
        exit: Arc::default(),
        permissions: Arc::default(),
        questions: QuestionCell::default(),
    };
    let live = Arc::new(Live {
        held: Mutex::default(),
        open_subagents: Mutex::default(),
        handle: Mutex::new(Some(
            AgentHandle::new(receiver, Box::new(control)).split().1,
        )),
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
    lock(&manager.live).insert(session_id.clone(), live.clone());
    (workspace, environment, manager, session_id, live)
}

#[test]
fn a_second_question_waits_for_the_first_one_to_be_answered() {
    let (_workspace, _environment, manager, id, live) = running_session();
    let questions = |text: &str| serde_json::json!([{ "question": text }]);
    manager.queue_question_request(&id, &live, "first".to_string(), questions("A?"));
    manager.queue_question_request(&id, &live, "second".to_string(), questions("B?"));
    let shown = |manager: &SessionManager| {
        manager
            .get(&id)
            .unwrap()
            .pending_question
            .map(|question| question.tool_use_id)
    };
    assert_eq!(shown(&manager).as_deref(), Some("first"));
    manager.clear_question(&id);
    manager.show_hosted_permission(&id, &live);
    assert_eq!(shown(&manager).as_deref(), Some("second"));
}

#[test]
fn a_question_of_an_ended_turn_is_replaced_by_the_next_one() {
    let (_workspace, _environment, manager, id, live) = running_session();
    let questions = |text: &str| serde_json::json!([{ "question": text }]);
    manager.queue_question_request(&id, &live, "first".to_string(), questions("A?"));
    let turn_end = AgentEvent::TurnEnded {
        subtype: None,
        is_error: false,
        result: String::new(),
        cost_usd: None,
        usage: None,
        duration_ms: None,
    };
    manager.apply_agent_event(&id, &live, turn_end, None, None);
    manager.queue_question_request(&id, &live, "second".to_string(), questions("B?"));
    let shown = manager.get(&id).unwrap().pending_question;
    assert_eq!(
        shown.map(|question| question.tool_use_id).as_deref(),
        Some("second")
    );
}

#[test]
fn a_streamed_message_survives_the_events_that_do_not_end_it() {
    let (_workspace, _environment, manager, id, live) = running_session();
    let text = |text: &str| AgentEvent::Text {
        text: text.to_string(),
    };
    manager.apply_agent_event(&id, &live, text("see /tmp/sho"), None, None);
    let log = AgentEvent::Log {
        line: "working".to_string(),
    };
    manager.apply_agent_event(&id, &live, log, None, None);
    manager.apply_agent_event(&id, &live, text("t.png"), None, None);
    assert_eq!(lock(&live.message_text).1, "see /tmp/shot.png");
    assert_eq!(
        manager.get(&id).unwrap().last_text.as_deref(),
        Some("see /tmp/shot.png")
    );
}
