//! A conversation continues on a provider that takes one prompt per process: the session stays
//! open between turns, and each reply runs a new process of the same provider on the same record.

use std::sync::Arc;

use aidp_gateway::models::enums::{SessionEventKind, SessionStatus};
use aidp_gateway::models::ApiError;
use aidp_gateway::sessions::SessionRecord;
use serde_json::json;

use crate::common_scripted::held_runner::{HeldRunner, HeldScript};
use crate::common_scripted::session_stack::SessionStack;

const PROVIDERS: &str = include_str!("fixtures/gemini_provider/providers.json");
const FIRST_TURN: &str = include_str!("fixtures/gemini/success.jsonl");
const SECOND_TURN: &str = include_str!("fixtures/gemini/follow_up.jsonl");
const FAILED_TURN: &str = include_str!("fixtures/gemini/result_error.jsonl");
const NO_SESSION_ID: &str = include_str!("fixtures/gemini/no_init.jsonl");
const INIT_ONLY: &str = include_str!("fixtures/gemini/init_only.jsonl");
const GEMINI: &str = "gemini";
const PROVIDER_SESSION_ID: &str = "6f1d1b52-0f34-4c63-9a57-1d2a3c4b5e60";
const REPLY: &str = "and what about the tests?";
const RESUME_FLAG: &str = "--resume";
const ENDED_EVENT: &str = "session.ended";
const TURN_END_EVENT: &str = "session.turn_end";
const EVENT_TYPE_KEY: &str = "type";
const BAD_REQUEST: u16 = 400;
const BAD_REQUEST_CODE: &str = "bad_request";
const NO_SESSION_MESSAGE: &str =
    "cannot continue the conversation: the provider reported no session id";
const TURN_RUNNING_MESSAGE: &str = "a turn is running: wait for it to end before replying";
const UNSUPPORTED_MESSAGE: &str = "this provider does not support the requested session control";
const FIRST_USAGE: (u64, u64, u64) = (100, 30, 20);
const TOTAL_USAGE: (u64, u64, u64) = (145, 40, 25);

fn stack(tag: &str, scripts: Vec<HeldScript>) -> (SessionStack, Arc<HeldRunner>) {
    let runner = Arc::new(HeldRunner::new(scripts));
    (
        SessionStack::new(tag, runner.clone(), Some(PROVIDERS)),
        runner,
    )
}

fn gemini_request(stack: &SessionStack, keep_open: bool) -> aidp_gateway::sessions::StartRequest {
    let mut request = stack.request("list the files", keep_open);
    request.provider = Some(GEMINI.to_string());
    request.model = Some("sonnet".to_string());
    request
}

fn turns_are(turns: u32) -> impl Fn(&SessionRecord) -> bool {
    move |record| record.turns == turns
}

fn usage_of(record: &SessionRecord) -> (u64, u64, u64) {
    let usage = record.usage.as_ref().expect("usage is counted");
    (usage.input, usage.output, usage.cache_read)
}

fn bus_events(stack: &SessionStack, name: &str) -> usize {
    stack
        .bus
        .recent(1000, 0)
        .iter()
        .filter(|event| event[EVENT_TYPE_KEY] == name)
        .count()
}

fn kinds(stack: &SessionStack, id: &str) -> Vec<String> {
    stack
        .manager
        .events(id)
        .iter()
        .filter_map(|event| event["kind"].as_str().map(str::to_string))
        .collect()
}

#[test]
fn an_interactive_session_stays_open_after_a_good_turn() {
    let (stack, runner) = stack("follow_up_open", vec![HeldScript::ending(FIRST_TURN, 0)]);
    let record = stack.start(gemini_request(&stack, true));
    stack.wait_for(&record.id, "the first turn", turns_are(1));
    std::thread::sleep(std::time::Duration::from_millis(200));
    let session = stack.manager.get(&record.id).unwrap();
    assert_eq!(session.status, SessionStatus::Running);
    assert_eq!(session.ended_at, None);
    assert_eq!(
        session.provider_session_id.as_deref(),
        Some(PROVIDER_SESSION_ID)
    );
    assert!(stack.manager.is_running(&record.id));
    assert_eq!(stack.manager.running_count(), 1);
    assert_eq!(bus_events(&stack, ENDED_EVENT), 0);
    assert_eq!(bus_events(&stack, TURN_END_EVENT), 1);
    assert_eq!(runner.spawned(), 1);
    stack.manager.cancel(&record.id).unwrap();
}

#[test]
fn a_reply_resumes_the_provider_session_in_a_new_process_of_the_same_record() {
    let (stack, runner) = stack(
        "follow_up_reply",
        vec![
            HeldScript::ending(FIRST_TURN, 0),
            HeldScript::ending(SECOND_TURN, 0),
        ],
    );
    let record = stack.start(gemini_request(&stack, true));
    stack.wait_for(&record.id, "the first turn", turns_are(1));
    std::thread::sleep(std::time::Duration::from_millis(200));
    assert_eq!(
        usage_of(&stack.manager.get(&record.id).unwrap()),
        FIRST_USAGE
    );
    stack
        .manager
        .reply(&record.id, &json!({ "text": REPLY }))
        .unwrap();
    stack.wait_for(&record.id, "the second turn", turns_are(2));
    assert_eq!(runner.spawned(), 2);
    let specs = runner.specs.lock().unwrap();
    assert_eq!(specs[1].program, specs[0].program);
    assert_eq!(specs[1].cwd, specs[0].cwd);
    assert_eq!(specs[1].envs, specs[0].envs);
    let resume = specs[1]
        .args
        .iter()
        .position(|argument| argument == RESUME_FLAG)
        .expect("the second process resumes the session");
    assert_eq!(specs[1].args[resume + 1], PROVIDER_SESSION_ID);
    assert!(!specs[0].args.iter().any(|argument| argument == RESUME_FLAG));
    drop(specs);
    assert_eq!(runner.stdin_text(1), REPLY);

    let session = stack.manager.get(&record.id).unwrap();
    assert_eq!(session.status, SessionStatus::Running);
    assert_eq!(session.turns, 2);
    assert_eq!(usage_of(&session), TOTAL_USAGE);
    assert_eq!(session.last_text.as_deref(), Some("Second answer."));
    assert!(kinds(&stack, &record.id)
        .iter()
        .any(|kind| kind == SessionEventKind::UserMessage.as_str()));
    assert_eq!(bus_events(&stack, TURN_END_EVENT), 2);
    assert_eq!(bus_events(&stack, ENDED_EVENT), 0);
    stack.manager.cancel(&record.id).unwrap();
}

#[test]
fn a_failed_turn_ends_the_session_failed() {
    let (stack, _runner) = stack(
        "follow_up_failed_first",
        vec![HeldScript::ending(FAILED_TURN, 1)],
    );
    let record = stack.start(gemini_request(&stack, true));
    let session = stack.wait_until_ended(&record.id);
    assert_eq!(session.status, SessionStatus::Failed);
    assert!(!stack.manager.is_running(&record.id));

    let (stack, _runner) = stack_after_good_turn_then_failure();
    let record = stack.start(gemini_request(&stack, true));
    stack.wait_for(&record.id, "the first turn", turns_are(1));
    stack
        .manager
        .reply(&record.id, &json!({ "text": REPLY }))
        .unwrap();
    let session = stack.wait_until_ended(&record.id);
    assert_eq!(session.status, SessionStatus::Failed);
    assert_eq!(stack.manager.running_count(), 0);
}

fn stack_after_good_turn_then_failure() -> (SessionStack, Arc<HeldRunner>) {
    stack(
        "follow_up_failed_second",
        vec![
            HeldScript::ending(FIRST_TURN, 0),
            HeldScript::ending(FAILED_TURN, 1),
        ],
    )
}

#[test]
fn an_autonomous_session_ends_after_one_turn() {
    let (stack, runner) = stack(
        "follow_up_autonomous",
        vec![HeldScript::ending(FIRST_TURN, 0)],
    );
    let record = stack.start(gemini_request(&stack, false));
    let session = stack.wait_until_ended(&record.id);
    assert_eq!(session.status, SessionStatus::Done);
    assert_eq!(runner.spawned(), 1);
    assert!(!stack.manager.is_running(&record.id));
    let error = stack
        .manager
        .reply(&record.id, &json!({ "text": REPLY }))
        .expect_err("an ended session takes no reply");
    assert_eq!(ApiError::from(&error).status.status(), BAD_REQUEST);
}

#[test]
fn a_reply_to_an_autonomous_session_that_cannot_take_input_is_refused_with_the_typed_error() {
    let (stack, _runner) = stack("follow_up_unsupported", vec![HeldScript::held(FIRST_TURN)]);
    let record = stack.start(gemini_request(&stack, false));
    stack.wait_for(&record.id, "the first turn", turns_are(1));
    let error = stack
        .manager
        .reply(&record.id, &json!({ "text": REPLY }))
        .expect_err("the provider takes no live input");
    let api = ApiError::from(&error);
    assert_eq!(api.status.status(), BAD_REQUEST);
    assert_eq!(api.status.code(), BAD_REQUEST_CODE);
    assert_eq!(api.message, UNSUPPORTED_MESSAGE);
    stack.manager.cancel(&record.id).unwrap();
}

#[test]
fn a_reply_without_a_captured_session_id_is_refused_and_the_session_stays_open() {
    let (stack, runner) = stack(
        "follow_up_no_id",
        vec![HeldScript::ending(NO_SESSION_ID, 0)],
    );
    let record = stack.start(gemini_request(&stack, true));
    stack.wait_for(&record.id, "the first turn", turns_are(1));
    std::thread::sleep(std::time::Duration::from_millis(200));
    let error = stack
        .manager
        .reply(&record.id, &json!({ "text": REPLY }))
        .expect_err("no session id to resume");
    let api = ApiError::from(&error);
    assert_eq!(api.status.status(), BAD_REQUEST);
    assert_eq!(api.status.code(), BAD_REQUEST_CODE);
    assert_eq!(api.message, NO_SESSION_MESSAGE);
    assert_eq!(runner.spawned(), 1);
    assert_eq!(
        stack.manager.get(&record.id).unwrap().status,
        SessionStatus::Running
    );
    stack.manager.cancel(&record.id).unwrap();
}

#[test]
fn cancelling_a_parked_session_ends_it_and_frees_what_it_held() {
    let (stack, _runner) = stack("follow_up_cancel", vec![HeldScript::ending(FIRST_TURN, 0)]);
    let record = stack.start(gemini_request(&stack, true));
    stack.wait_for(&record.id, "the first turn", turns_are(1));
    std::thread::sleep(std::time::Duration::from_millis(200));
    assert_eq!(stack.manager.running_count(), 1);
    stack.manager.cancel(&record.id).unwrap();
    let session = stack.manager.get(&record.id).unwrap();
    assert_eq!(session.status, SessionStatus::Cancelled);
    assert!(session.ended_at.is_some());
    assert!(!stack.manager.is_running(&record.id));
    assert_eq!(stack.manager.running_count(), 0);
    assert_eq!(bus_events(&stack, ENDED_EVENT), 1);
    assert_eq!(stack.manager.queue_depth(), 0);
    let next = stack.start(gemini_request(&stack, true));
    assert_eq!(next.status, SessionStatus::Running);
    stack.manager.cancel(&next.id).unwrap();
}

#[test]
fn a_reply_while_a_turn_runs_is_refused_and_an_interrupt_keeps_the_session_open() {
    let (stack, runner) = stack(
        "follow_up_interrupt",
        vec![
            HeldScript::held(INIT_ONLY),
            HeldScript::ending(SECOND_TURN, 0),
        ],
    );
    let record = stack.start(gemini_request(&stack, true));
    stack.wait_for(&record.id, "the session id", |record| {
        record.provider_session_id.is_some()
    });
    let error = stack
        .manager
        .reply(&record.id, &json!({ "text": REPLY }))
        .expect_err("the turn is still running");
    assert_eq!(ApiError::from(&error).message, TURN_RUNNING_MESSAGE);

    stack.manager.interrupt(&record.id).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(200));
    let session = stack.manager.get(&record.id).unwrap();
    assert_eq!(session.status, SessionStatus::Running);
    assert!(stack.manager.is_running(&record.id));
    assert_eq!(bus_events(&stack, ENDED_EVENT), 0);

    stack
        .manager
        .reply(&record.id, &json!({ "text": REPLY }))
        .unwrap();
    stack.wait_for(&record.id, "the turn after the interrupt", turns_are(1));
    assert_eq!(runner.spawned(), 2);
    stack.manager.cancel(&record.id).unwrap();
}

#[test]
fn shutting_down_ends_a_parked_session() {
    let (stack, _runner) = stack(
        "follow_up_shutdown",
        vec![HeldScript::ending(FIRST_TURN, 0)],
    );
    let record = stack.start(gemini_request(&stack, true));
    stack.wait_for(&record.id, "the first turn", turns_are(1));
    std::thread::sleep(std::time::Duration::from_millis(200));
    stack.manager.shutdown();
    let session = stack.manager.get(&record.id).unwrap();
    assert_eq!(session.status, SessionStatus::Orphaned);
    assert_eq!(stack.manager.running_count(), 0);
    assert_eq!(bus_events(&stack, ENDED_EVENT), 1);
}
