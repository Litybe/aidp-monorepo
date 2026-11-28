//! Everything the engine sends to a running agent goes through the provider control: the bytes a
//! Claude child receives, and the typed refusal of a provider that takes no input.

use std::sync::Arc;
use std::time::Duration;

use aidp_agents::AgentError;
use aidp_gateway::models::enums::SessionStatus;
use aidp_testkit::fake_provider::FakeProvider;
use aidp_testkit::fake_provider_script::FakeScript;
use serde_json::json;

use crate::common_scripted::held_runner::{HeldRunner, HeldScript};
use crate::common_scripted::session_stack::SessionStack;

const INIT: &str = include_str!("fixtures/session_input/init.jsonl");
const ASK_TOOL_USE: &str = include_str!("fixtures/session_input/ask_tool_use.jsonl");
const ASK_WITH_REQUEST: &str = include_str!("fixtures/session_input/ask_with_request.jsonl");
const PROMPT: &str = "start here";
const FOLLOW_UP: &str = "and then the tests";
const FAKE_PROVIDER: &str = "fake";
const QUESTION: &str = "Which colour, red or blue?";
const REQUEST_ID: &str = "a47c8cda-f0b7-4b32-96a2-21f57e1140ad";
const TOOL_USE_ID: &str = "toolu_01Bk2br9Cu9mWBWThSs1JZjo";
const HOLD: Duration = Duration::from_secs(30);
const INITIAL_LINE: &str =
    "{\"type\":\"user\",\"message\":{\"role\":\"user\",\"content\":\"start here\"}}\n";
const FOLLOW_UP_LINE: &str =
    "{\"message\":{\"content\":\"and then the tests\",\"role\":\"user\"},\"type\":\"user\"}\n";
const INTERRUPT_HEAD: &str = "{\"request\":{\"subtype\":\"interrupt\"},\"request_id\":\"";
const INTERRUPT_TAIL: &str = "\",\"type\":\"control_request\"}\n";
const ANSWER_HEAD: &str = concat!(
    "{\"response\":{\"request_id\":\"a47c8cda-f0b7-4b32-96a2-21f57e1140ad\",",
    "\"response\":{\"behavior\":\"allow\",\"updatedInput\":{\"answers\":",
    "{\"Which colour, red or blue?\":\"Blue\"},\"questions\":"
);
const ANSWER_TAIL: &str = "}},\"subtype\":\"success\"},\"type\":\"control_response\"}\n";
const TOOL_RESULT_LINE: &str = concat!(
    "{\"message\":{\"content\":[{\"content\":\"User answers:\\n- Which colour, red or blue?",
    "\\n  \u{2192} Blue\",\"tool_use_id\":\"toolu_01Bk2br9Cu9mWBWThSs1JZjo\",",
    "\"type\":\"tool_result\"}],\"role\":\"user\"},\"type\":\"user\"}\n"
);

fn claude_stack(tag: &str, stream: &str) -> (SessionStack, Arc<HeldRunner>) {
    let runner = Arc::new(HeldRunner::new(vec![HeldScript::held(stream)]));
    (SessionStack::new(tag, runner.clone(), None), runner)
}

fn answer_body() -> serde_json::Value {
    json!({ "answers": { QUESTION: { "answer": "Blue" } }, "toolUseId": TOOL_USE_ID })
}

#[test]
fn the_first_prompt_is_the_line_claude_always_received() {
    let (stack, runner) = claude_stack("input_first_prompt", INIT);
    let record = stack.start(stack.request(PROMPT, true));
    stack.wait_for(&record.id, "the init event", |record| {
        record.provider_session_id.is_some() || record.claude_session_id.is_some()
    });
    assert_eq!(runner.stdin_text(0), INITIAL_LINE);
    stack.manager.cancel(&record.id).unwrap();
}

#[test]
fn a_follow_up_message_reaches_the_child_as_the_same_line() {
    let (stack, runner) = claude_stack("input_follow_up", INIT);
    let record = stack.start(stack.request(PROMPT, true));
    stack
        .manager
        .reply(&record.id, &json!({ "text": FOLLOW_UP }))
        .unwrap();
    assert_eq!(
        runner.stdin_text(0),
        format!("{INITIAL_LINE}{FOLLOW_UP_LINE}")
    );
    stack.manager.cancel(&record.id).unwrap();
}

#[test]
fn an_interrupt_is_the_control_request_claude_always_received() {
    let (stack, runner) = claude_stack("input_interrupt", INIT);
    let record = stack.start(stack.request(PROMPT, true));
    stack.manager.interrupt(&record.id).unwrap();
    let written = runner.stdin_text(0);
    let interrupt = written.strip_prefix(INITIAL_LINE).expect("prompt first");
    let request_id = interrupt
        .strip_prefix(INTERRUPT_HEAD)
        .and_then(|rest| rest.strip_suffix(INTERRUPT_TAIL))
        .expect("the interrupt line");
    assert_eq!(request_id.len(), 36);
    assert!(stack.manager.get(&record.id).unwrap().status == SessionStatus::Running);
    stack.manager.cancel(&record.id).unwrap();
}

#[test]
fn an_answer_to_a_host_request_is_the_control_response_claude_always_received() {
    let (stack, runner) = claude_stack("input_answer_request", ASK_WITH_REQUEST);
    let record = stack.start(stack.request(PROMPT, true));
    stack.wait_for(&record.id, "the question", |record| {
        record
            .pending_question
            .as_ref()
            .is_some_and(|question| question.control_request_id.as_deref() == Some(REQUEST_ID))
    });
    stack.manager.reply(&record.id, &answer_body()).unwrap();
    let written = runner.stdin_text(0);
    let answer = written.strip_prefix(INITIAL_LINE).expect("prompt first");
    assert!(answer.starts_with(ANSWER_HEAD), "{answer}");
    assert!(answer.ends_with(ANSWER_TAIL), "{answer}");
    stack.manager.cancel(&record.id).unwrap();
}

#[test]
fn an_answer_to_a_tool_call_is_the_tool_result_claude_always_received() {
    let (stack, runner) = claude_stack("input_answer_tool", ASK_TOOL_USE);
    let record = stack.start(stack.request(PROMPT, true));
    stack.wait_for(&record.id, "the question", |record| {
        record
            .pending_question
            .as_ref()
            .is_some_and(|question| question.control_request_id.is_none())
    });
    stack.manager.reply(&record.id, &answer_body()).unwrap();
    assert_eq!(
        runner.stdin_text(0),
        format!("{INITIAL_LINE}{TOOL_RESULT_LINE}")
    );
    stack.manager.cancel(&record.id).unwrap();
}

#[test]
fn a_provider_without_live_input_refuses_every_input_with_the_typed_error() {
    let stack = SessionStack::new(
        "input_unsupported",
        Arc::new(HeldRunner::new(vec![HeldScript::held(INIT)])),
        None,
    );
    let provider = Arc::new(FakeProvider::new(FakeScript::new().delay(HOLD)));
    let manager = stack.manager.clone().with_provider(FAKE_PROVIDER, provider);
    let mut request = stack.request(PROMPT, true);
    request.provider = Some(FAKE_PROVIDER.to_string());
    let record = stack.start(request);
    for result in [
        manager.reply(&record.id, &json!({ "text": FOLLOW_UP })),
        manager.interrupt(&record.id),
    ] {
        let error = result.expect_err("input is refused");
        assert!(matches!(
            error.downcast_ref::<AgentError>(),
            Some(AgentError::UnsupportedControl)
        ));
    }
    manager.cancel(&record.id).unwrap();
}
