use aidp_agents::{models::token_usage::TokenUsage, AgentEvent};
use serde_json::{json, Value};

use super::{clean_labels, resolve_model, review_events, strip_provider};
use crate::models::enums::AcpAgentRequest;
use crate::models::{
    AcpClientCapabilities, AcpElicitationCapabilities, AcpFormElicitationCapabilities,
    AcpFsCapabilities, HermesAcpTranslator,
};

const TOOL_CALL: &str = include_str!("../fixtures/hermes_acp/tool_call.jsonl");
const INTERRUPT: &str = include_str!("../fixtures/hermes_acp/interrupt.jsonl");
const RESUME: &str = include_str!("../fixtures/hermes_acp/resume.jsonl");
const RESUME_ONESHOT: &str = include_str!("../fixtures/hermes_acp/resume_oneshot.jsonl");
const PERMISSION: &str = include_str!("../fixtures/hermes_acp/permission.jsonl");
const BACKGROUND: &str = include_str!("../fixtures/hermes_acp/background_delegation.jsonl");
const ERROR: &str = include_str!("../fixtures/hermes_acp/error.jsonl");

const DIRECTION_KEY: &str = "dir";
const OUTGOING: &str = "out";
const FRAME_KEY: &str = "frame";
const MODEL: &str = "claude-haiku-5-5";
const FALLBACK_MODEL: &str = "claude-sonnet-5-5";
const SESSION_ID: &str = "local-fde9e1eb1bd6ffacc2dd068f001e40a0456182cabc8ffe39ad9cb42dea075a13";
const TOOL_NAME: &str = "read_file";
const TOOL_OUTPUT_PART: &str = "zebre";
const CONTEXT_TOKENS: u64 = 23_695;
const CONTEXT_WINDOW: u64 = 1_000_000;
const ALLOW_ONCE: &str = "allow_once";
const EDIT_APPROVAL_ID: &str = "edit-approval-1";
const FAILED_TOOL_ID: &str = "toolu_01TU27swMniyL8TXuKhCrFWC";
const NOT_FOUND: &str = "not_found";
const SUCCESS: &str = "success";
const INTERRUPTED: &str = "interrupted";
const PROMPT_COUNT: usize = 2;

fn replay(source: &str) -> (HermesAcpTranslator, Vec<AgentEvent>) {
    let mut translator = HermesAcpTranslator::default();
    let mut events = Vec::new();
    for line in source.lines() {
        let entry: Value = serde_json::from_str(line).expect("fixture line");
        if entry[DIRECTION_KEY] == OUTGOING {
            translator.observe_outgoing(&entry[FRAME_KEY]);
        } else {
            events.extend(translator.translate_incoming(&entry[FRAME_KEY]));
        }
    }
    (translator, events)
}

fn turn_ends(events: &[AgentEvent]) -> Vec<&AgentEvent> {
    events
        .iter()
        .filter(|event| matches!(event, AgentEvent::TurnEnded { .. }))
        .collect()
}

fn position_of(events: &[AgentEvent], wanted: fn(&AgentEvent) -> bool) -> usize {
    events.iter().position(wanted).expect("event present")
}

#[test]
fn tool_call_maps_tool_use_result_context_and_turn_end() {
    let (translator, events) = replay(TOOL_CALL);
    assert!(events.iter().any(|event| matches!(event,
        AgentEvent::ToolUse { name, .. } if name == TOOL_NAME)));
    assert!(events.iter().any(|event| matches!(event,
        AgentEvent::ToolResult { output, is_error: false, .. }
            if output.as_str().is_some_and(|text| text.contains(TOOL_OUTPUT_PART)))));
    assert!(events.iter().any(|event| *event
        == AgentEvent::ContextUsage {
            tokens: CONTEXT_TOKENS,
            model: Some(MODEL.to_string()),
            window: Some(CONTEXT_WINDOW),
        }));
    assert!(events.iter().any(|event| *event
        == AgentEvent::TurnEnded {
            is_error: false,
            subtype: Some(SUCCESS.to_string()),
            result: "secret".to_string(),
            cost_usd: None,
            usage: Some(TokenUsage {
                input: 6,
                output: 127,
                cache_creation: 23_684,
                cache_read: 23_491
            }),
            duration_ms: None,
        }));
    assert!(!translator.prompt_in_flight());
    assert_eq!(translator.session_id(), Some(SESSION_ID));
}

#[test]
fn cancelled_prompt_ends_as_interrupted_not_error() {
    let (_, events) = replay(INTERRUPT);
    let ends = turn_ends(&events);
    assert_eq!(ends.len(), 1);
    assert!(matches!(ends[0], AgentEvent::TurnEnded {
        is_error: false, subtype: Some(subtype), ..
    } if subtype == INTERRUPTED));
}

#[test]
fn load_replay_is_dropped_and_context_follows() {
    for source in [RESUME, RESUME_ONESHOT] {
        let (_, events) = replay(source);
        let started = position_of(&events, |event| {
            matches!(event, AgentEvent::SessionStarted { .. })
        });
        assert!(!events[..started].iter().any(|event| matches!(
            event,
            AgentEvent::Text { .. } | AgentEvent::Thinking { .. } | AgentEvent::ToolUse { .. }
        )));
        assert!(events[started..]
            .iter()
            .any(|event| matches!(event, AgentEvent::ContextUsage { .. })));
        assert_eq!(turn_ends(&events).len(), 1);
    }
}

#[test]
fn permission_is_accepted_and_failed_tool_is_an_error() {
    let (mut translator, events) = replay(PERMISSION);
    let requests = translator.take_agent_requests();
    assert_eq!(requests.len(), 1);
    let AcpAgentRequest::AutoAccept { reply } = &requests[0] else {
        panic!("auto accept expected");
    };
    assert_eq!(reply["result"]["outcome"]["optionId"], ALLOW_ONCE);
    assert_eq!(reply["id"], 0);
    assert!(!events.iter().any(|event| matches!(event,
        AgentEvent::ToolResult { id, .. } if id == EDIT_APPROVAL_ID)));
    assert!(events.iter().any(|event| matches!(event,
        AgentEvent::ToolResult { id, is_error: true, .. } if id == FAILED_TOOL_ID)));
}

#[test]
fn background_turn_is_forwarded_without_synthetic_end() {
    let (_, events) = replay(BACKGROUND);
    let ends = turn_ends(&events);
    assert_eq!(ends.len(), PROMPT_COUNT);
    let first = position_of(&events, |event| {
        matches!(event, AgentEvent::TurnEnded { .. })
    });
    assert!(events[first + 1..]
        .iter()
        .any(|event| matches!(event, AgentEvent::ToolUse { .. })));
    assert!(events[first + 1..]
        .iter()
        .any(|event| matches!(event, AgentEvent::Text { .. })));
}

#[test]
fn delegate_tasks_keep_their_option_and_model_when_the_call_carries_raw_input() {
    let mut translator = HermesAcpTranslator::default();
    let frame = json!({"jsonrpc": "2.0", "method": "session/update", "params": {"update": {
        "sessionUpdate": "tool_call",
        "toolCallId": "d1",
        "title": "delegate_task: 1 tasks: lire",
        "content": [{"type": "content", "content": {"type": "text", "text": "Delegating 1 tasks\n\n1. lire"}}],
        "rawInput": {"tasks": [{"goal": "lire", "option": "lecture", "model": "claude-haiku-5-5"}]},
    }}});
    let events = translator.translate_incoming(&frame);
    let [AgentEvent::ToolUse { input, .. }] = events.as_slice() else {
        panic!("one tool use");
    };
    assert_eq!(input["tasks"][0]["model"], "claude-haiku-5-5");
    assert_eq!(input["tasks"][0]["option"], "lecture");
    let empty = json!({"jsonrpc": "2.0", "method": "session/update", "params": {"update": {
        "sessionUpdate": "tool_call",
        "toolCallId": "d2",
        "title": "delegate_task: 1 tasks: lire",
        "content": [{"type": "content", "content": {"type": "text", "text": "Delegating 1 tasks\n\n1. lire"}}],
        "rawInput": {"tasks": []},
    }}});
    let fallback = translator.translate_incoming(&empty);
    let [AgentEvent::ToolUse { input, .. }] = fallback.as_slice() else {
        panic!("one fallback tool use");
    };
    assert_eq!(input["tasks"][0]["goal"], "lire");
}

#[test]
fn failed_load_is_surfaced_and_model_follows_fallback() {
    let (translator, events) = replay(ERROR);
    assert_eq!(translator.start_error(), Some(NOT_FOUND));
    assert!(events
        .iter()
        .any(|event| matches!(event, AgentEvent::Log { line } if line.contains(NOT_FOUND))));
    assert_eq!(translator.model(), Some(FALLBACK_MODEL));
}

fn reply_choice(
    translator: &mut HermesAcpTranslator,
    request_id: &str,
    choice: Option<&str>,
) -> Option<Value> {
    let answers: Vec<aidp_agents::AgentAnswer> = choice
        .into_iter()
        .map(|text| aidp_agents::AgentAnswer {
            index: 0,
            question: String::new(),
            labels: vec![text.to_string()],
            note: None,
        })
        .collect();
    translator.clarify_reply(request_id, &answers)
}

#[test]
fn clarify_card_asks_a_question_and_replies_with_the_choice_or_skip() {
    let permission = |id: u64| {
        json!({"jsonrpc": "2.0", "id": id, "method": "session/request_permission",
        "params": {"toolCall": {"toolCallId": "clarify-1", "title": "Which one?"},
            "options": [{"optionId": "choice-0", "name": "Red", "kind": "allow_once"},
                        {"optionId": "skip", "name": "Skip", "kind": "reject_once"}]}})
    };
    let mut translator = HermesAcpTranslator::default();
    let events = translator.translate_incoming(&permission(0));
    assert!(matches!(&events[0], AgentEvent::Question { id, .. } if id == "0"));
    let chosen = reply_choice(&mut translator, "0", Some("Red")).expect("pending");
    assert_eq!(chosen["result"]["outcome"]["optionId"], "choice-0");
    translator.translate_incoming(&permission(1));
    let skipped = reply_choice(&mut translator, "1", None).expect("pending");
    assert_eq!(skipped["result"]["outcome"]["optionId"], "skip");
    assert!(reply_choice(&mut translator, "1", None).is_none());
}

#[test]
fn provider_prefix_is_stripped() {
    assert_eq!(
        strip_provider("anthropic:claude-haiku-5-5"),
        "claude-haiku-5-5"
    );
    assert_eq!(strip_provider("custom:freellm:auto:smart"), "auto:smart");
    assert_eq!(strip_provider("plain"), "plain");
}

#[test]
fn a_late_reply_of_an_abandoned_prompt_ends_no_turn() {
    let mut translator = HermesAcpTranslator::default();
    translator.observe_outgoing(
        &json!({"jsonrpc": "2.0", "id": 6, "method": "session/prompt",
        "params": {"sessionId": SESSION_ID, "prompt": []}}),
    );
    translator.abandon_prompt();
    let late = json!({"jsonrpc": "2.0", "id": 6, "result": {"stopReason": "end_turn"}});
    assert!(translator.translate_incoming(&late).is_empty());
    assert!(!translator.prompt_in_flight());
}

#[test]
fn a_clarify_reply_keeps_the_type_of_the_request_id() {
    let mut translator = HermesAcpTranslator::default();
    let request = json!({"jsonrpc": "2.0", "id": "abc", "method": "session/request_permission",
        "params": {"toolCall": {"toolCallId": "clarify-1", "title": "Which one?"},
            "options": [{"optionId": "choice-0", "name": "Red", "kind": "allow_once"}]}});
    translator.translate_incoming(&request);
    let reply = reply_choice(&mut translator, "abc", Some("choice-0")).unwrap();
    assert_eq!(reply["id"], "abc");
}

fn picker() -> Vec<String> {
    [
        "antigravity-subscription-directsdk:gemini-helium",
        "antigravity-subscription-directsdk:claude-sonnet-5-5",
        "anthropic:claude-sonnet-5-5",
        "anthropic:claude-haiku-5-5",
        "custom:freellm:auto:smart",
    ]
    .map(str::to_string)
    .to_vec()
}

const EFFORTS: [&str; 3] = ["low", "medium", "high"];

#[test]
fn a_model_resolves_to_the_picker_value_of_its_provider() {
    let choices = picker();
    let agy = resolve_model(&choices, Some("antigravity"), "gemini-helium", &EFFORTS);
    assert_eq!(
        agy.value,
        "antigravity-subscription-directsdk:gemini-helium"
    );
    assert_eq!(agy.bare, "gemini-helium");
    assert_eq!(agy.effort, None);
    let free = resolve_model(&choices, Some("freellm"), "auto:smart", &EFFORTS);
    assert_eq!(free.value, "custom:freellm:auto:smart");
    assert_eq!(free.bare, "auto:smart");
    let exact = resolve_model(&choices, Some("anthropic"), "claude-haiku-5-5", &EFFORTS);
    assert_eq!(exact.value, "anthropic:claude-haiku-5-5");
    let same_model_other_provider =
        resolve_model(&choices, Some("antigravity"), "claude-sonnet-5-5", &EFFORTS);
    assert_eq!(
        same_model_other_provider.value,
        "antigravity-subscription-directsdk:claude-sonnet-5-5"
    );
}

#[test]
fn an_effort_suffix_is_split_from_the_model() {
    let choices = picker();
    let split = resolve_model(
        &choices,
        Some("antigravity"),
        "gemini-helium-high",
        &EFFORTS,
    );
    assert_eq!(
        split.value,
        "antigravity-subscription-directsdk:gemini-helium"
    );
    assert_eq!(split.bare, "gemini-helium");
    assert_eq!(split.effort.as_deref(), Some("high"));
    let medium = resolve_model(
        &choices,
        Some("antigravity"),
        "claude-sonnet-5-5-medium",
        &EFFORTS,
    );
    assert_eq!(
        medium.value,
        "antigravity-subscription-directsdk:claude-sonnet-5-5"
    );
    assert_eq!(medium.effort.as_deref(), Some("medium"));
}

#[test]
fn an_unknown_model_falls_back_to_the_provider_prefixed_name() {
    let choices = picker();
    let unknown = resolve_model(&choices, Some("antigravity"), "mystery-model", &EFFORTS);
    assert_eq!(unknown.value, "antigravity:mystery-model");
    assert_eq!(unknown.bare, "mystery-model");
    assert_eq!(unknown.effort, None);
    let bare = resolve_model(&choices, None, "mystery-model", &EFFORTS);
    assert_eq!(bare.value, "mystery-model");
}

#[test]
fn tool_output_keeps_image_blocks_next_to_the_text() {
    let content = json!([
        {"type": "content", "content": {"type": "text", "text": "done"}},
        {"type": "content", "content": {"type": "image", "data": "AAAA", "mimeType": "image/png"}}
    ]);
    let output = super::tool_output(&content);
    assert_eq!(output[0]["text"], "done");
    assert_eq!(output[1]["source"]["media_type"], "image/png");
    assert_eq!(output[1]["source"]["data"], "AAAA");
    let text_only = json!([{"type": "content", "content": {"type": "text", "text": "x"}}]);
    assert_eq!(super::tool_output(&text_only), json!("x"));
}

const REVIEW_LINE: &str = "\u{1b}[2m  \u{1f4be} Self-improvement review: Skill 'git-rebase' patched \u{b7} Memory updated\u{1b}[0m";

#[test]
fn review_line_becomes_a_tool_call_and_its_result() {
    let events = review_events(REVIEW_LINE, "review-1");
    let summary = "Skill 'git-rebase' patched \u{b7} Memory updated";
    assert_eq!(
        events,
        vec![
            AgentEvent::ToolUse {
                id: "review-1".to_string(),
                name: "self_improvement_review".to_string(),
                input: json!({ "summary": summary }),
            },
            AgentEvent::ToolResult {
                id: "review-1".to_string(),
                output: json!(summary),
                is_error: false,
            },
        ]
    );
}

#[test]
fn other_stderr_lines_are_not_reviews() {
    assert!(review_events("2026-12-16 [INFO] agent: started", "review-2").is_empty());
    assert!(review_events("Self-improvement review:   ", "review-3").is_empty());
}

fn elicitation(id: u64, schema: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "elicitation/create",
        "params": {"sessionId": "s", "mode": "form", "message": "Which?",
            "requestedSchema": {"type": "object", "properties": {"answer": schema},
                "required": ["answer"]}}})
}

fn questions_of(events: &[AgentEvent]) -> &Value {
    match &events[0] {
        AgentEvent::Question { questions, .. } => questions,
        other => panic!("not a question: {other:?}"),
    }
}

fn question_of(events: &[AgentEvent]) -> &Value {
    &questions_of(events)[0]
}

#[test]
fn initialize_announces_form_elicitation() {
    let capabilities = AcpClientCapabilities {
        fs: AcpFsCapabilities {
            read_text_file: false,
            write_text_file: false,
        },
        terminal: false,
        elicitation: AcpElicitationCapabilities {
            form: AcpFormElicitationCapabilities {},
        },
    };
    let value = serde_json::to_value(capabilities).unwrap();
    assert_eq!(value["elicitation"], json!({"form": {}}));
}

#[test]
fn free_text_elicitation_accepts_the_text_or_cancels() {
    let mut translator = HermesAcpTranslator::default();
    let events = translator.translate_incoming(&elicitation(7, json!({"type": "string"})));
    let question = question_of(&events);
    assert_eq!(question["question"], "Which?");
    assert_eq!(question["options"], json!([]));
    assert_eq!(question["multiSelect"], false);
    assert!(matches!(
        translator.take_agent_requests()[0],
        AcpAgentRequest::Clarify { .. }
    ));
    let reply = reply_choice(&mut translator, "7", Some("blue")).expect("pending");
    assert_eq!(
        reply["result"],
        json!({"action": "accept", "content": {"answer": "blue"}})
    );
    translator.translate_incoming(&elicitation(8, json!({"type": "string"})));
    let skipped = reply_choice(&mut translator, "8", None).expect("pending");
    assert_eq!(skipped["result"], json!({"action": "cancel"}));
}

#[test]
fn single_and_multi_select_elicitations_answer_a_string_or_an_array() {
    let mut translator = HermesAcpTranslator::default();
    let single = json!({"type": "string", "enum": ["a", "b"]});
    let events = translator.translate_incoming(&elicitation(1, single.clone()));
    assert_eq!(
        question_of(&events)["options"],
        json!([{"label": "a"}, {"label": "b"}])
    );
    let reply = reply_choice(&mut translator, "1", Some("b")).expect("pending");
    assert_eq!(reply["result"]["content"]["answer"], "b");
    let multi = json!({"type": "array", "items": single});
    let events = translator.translate_incoming(&elicitation(2, multi.clone()));
    assert_eq!(question_of(&events)["multiSelect"], true);
    let reply = reply_choice(&mut translator, "2", Some("a, b")).expect("pending");
    assert_eq!(reply["result"]["content"]["answer"], json!(["a", "b"]));
    translator.translate_incoming(&elicitation(3, multi));
    let reply = reply_choice(&mut translator, "3", Some("a")).expect("pending");
    assert_eq!(reply["result"]["content"]["answer"], json!(["a"]));
}

fn permission_request(id: u64, options: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "session/request_permission",
        "params": {"toolCall": {"toolCallId": "call-1", "title": "terminal: ls"},
            "options": options}})
}

fn permission_options() -> Value {
    json!([{"optionId": "allow_once", "name": "Allow", "kind": "allow_once"},
        {"optionId": "reject_once", "name": "Deny", "kind": "reject_once"}])
}

#[test]
fn permission_is_relayed_when_asking_and_replied_by_option() {
    let mut translator = HermesAcpTranslator {
        ask_permissions: true,
        ..HermesAcpTranslator::default()
    };
    let events = translator.translate_incoming(&permission_request(4, permission_options()));
    assert!(
        matches!(&events[0], AgentEvent::PermissionRequest { id, tool, .. }
        if id == "4" && tool == "terminal: ls")
    );
    let allowed = translator.permission_reply("4", true).expect("pending");
    assert_eq!(allowed["result"]["outcome"]["optionId"], "allow_once");
    translator.translate_incoming(&permission_request(5, permission_options()));
    let denied = translator.permission_reply("5", false).expect("pending");
    assert_eq!(denied["result"]["outcome"]["optionId"], "reject_once");
    translator.translate_incoming(&permission_request(6, json!([permission_options()[0]])));
    let cancelled = translator.permission_reply("6", false).expect("pending");
    assert_eq!(
        cancelled["result"]["outcome"],
        json!({"outcome": "cancelled"})
    );
    assert!(translator.permission_reply("6", true).is_none());
}

#[test]
fn permission_is_auto_accepted_by_default_and_clarify_stays_a_card() {
    let mut translator = HermesAcpTranslator::default();
    let events = translator.translate_incoming(&permission_request(4, permission_options()));
    assert!(events.is_empty());
    assert!(matches!(
        translator.take_agent_requests()[0],
        AcpAgentRequest::AutoAccept { .. }
    ));
    let mut asking = HermesAcpTranslator {
        ask_permissions: true,
        ..HermesAcpTranslator::default()
    };
    let clarify = json!({"jsonrpc": "2.0", "id": 9, "method": "session/request_permission",
        "params": {"toolCall": {"toolCallId": "clarify-1", "title": "Q?"},
            "options": [{"optionId": "skip", "name": "Skip", "kind": "reject_once"}]}});
    assert!(matches!(
        asking.translate_incoming(&clarify)[0],
        AgentEvent::Question { .. }
    ));
}

#[test]
fn plan_and_mode_updates_map_to_events() {
    let mut translator = HermesAcpTranslator::default();
    let update = |update: Value| {
        json!({"jsonrpc": "2.0", "method": "session/update",
            "params": {"sessionId": "s", "update": update}})
    };
    let events = translator.translate_incoming(&update(json!({"sessionUpdate": "plan",
        "entries": [{"content": "one", "status": "completed", "priority": "high"},
                    {"content": "two", "status": "in_progress"},
                    {"content": "three", "status": "pending"}]})));
    let AgentEvent::TasksChanged { tasks } = &events[0] else {
        panic!("not tasks")
    };
    assert_eq!(tasks.len(), 3);
    assert_eq!(tasks[1].subject, "two");
    assert_eq!(tasks[1].status, aidp_agents::AgentTaskStatus::InProgress);
    let events = translator.translate_incoming(&update(
        json!({"sessionUpdate": "current_mode_update", "currentModeId": "plan"}),
    ));
    assert!(
        matches!(&events[0], AgentEvent::Notice { permission_mode: Some(mode), .. }
        if mode == "plan")
    );
}

fn clarify_tool_call(id: &str, text: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "method": "session/update",
        "params": {
            "sessionId": "s",
            "update": {
                "sessionUpdate": "tool_call",
                "toolCallId": id,
                "title": "clarify: questions",
                "content": [{"content": {"text": text}}]
            }
        }
    })
}

fn clarify_tool_result(id: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "method": "session/update",
        "params": {
            "sessionId": "s",
            "update": {
                "sessionUpdate": "tool_call_update",
                "toolCallId": id,
                "status": "completed",
                "content": []
            }
        }
    })
}

fn elicitation_with(id: Value, message: &str, schema: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "elicitation/create",
        "params": {
            "message": message,
            "requestedSchema": {"properties": {"answer": schema}}
        }
    })
}

const BATCH_Q1: &str = "Q1: layout?";
const BATCH_Q2: &str = "Q2: features?";
const BATCH_Q3: &str = "Q3: note?";

fn three_question_json() -> String {
    json!({
        "questions": [
            {"question": BATCH_Q1, "choices": ["One", "Many"]},
            {"question": BATCH_Q2, "choices": ["Arrows", "Chips"], "multi_select": true},
            {"question": BATCH_Q3}
        ]
    })
    .to_string()
}

#[test]
fn clarify_batch_groups_three_questions_and_auto_answers_rest() {
    let mut translator = HermesAcpTranslator::default();
    translator.translate_incoming(&clarify_tool_call(
        "clarify-batch-1",
        &three_question_json(),
    ));

    let events = translator.translate_incoming(&elicitation_with(
        json!(10),
        BATCH_Q1,
        json!({"type": "string", "enum": ["One (Recommended)", "Many"]}),
    ));
    let grouped = questions_of(&events);
    assert_eq!(grouped.as_array().unwrap().len(), 3);
    assert_eq!(grouped[0]["question"], BATCH_Q1);
    assert_eq!(grouped[1]["multiSelect"], true);
    assert_eq!(grouped[2]["question"], BATCH_Q3);
    assert!(matches!(
        translator.take_agent_requests().as_slice(),
        [AcpAgentRequest::Clarify { request_id }] if request_id == "10"
    ));

    let answers = vec![
        aidp_agents::AgentAnswer {
            index: 0,
            question: BATCH_Q1.to_string(),
            labels: vec!["One".to_string()],
            note: None,
        },
        aidp_agents::AgentAnswer {
            index: 1,
            question: BATCH_Q2.to_string(),
            labels: vec!["Arrows".to_string(), "Chips".to_string()],
            note: None,
        },
        aidp_agents::AgentAnswer {
            index: 2,
            question: BATCH_Q3.to_string(),
            labels: vec!["free text".to_string()],
            note: None,
        },
    ];
    let reply1 = translator.clarify_reply("10", &answers).unwrap();
    assert_eq!(reply1["id"], json!(10));
    assert_eq!(reply1["result"]["content"]["answer"], "One (Recommended)");

    let events2 = translator.translate_incoming(&elicitation_with(
        json!("req-2"),
        BATCH_Q2,
        json!({"type": "array", "items": {"enum": ["Arrows (Recommended)", "Chips"]}}),
    ));
    assert!(events2.is_empty());
    let requests2 = translator.take_agent_requests();
    assert_eq!(requests2.len(), 1);
    match &requests2[0] {
        AcpAgentRequest::AutoAccept { reply } => {
            assert_eq!(reply["id"], json!("req-2"));
            assert_eq!(
                reply["result"]["content"]["answer"],
                json!(["Arrows (Recommended)", "Chips"])
            );
        }
        other => panic!("expected auto-accept, got {other:?}"),
    }

    let events3 = translator.translate_incoming(&elicitation_with(
        json!(12),
        BATCH_Q3,
        json!({"type": "string"}),
    ));
    assert!(events3.is_empty());
    match &translator.take_agent_requests()[0] {
        AcpAgentRequest::AutoAccept { reply } => {
            assert_eq!(reply["id"], json!(12));
            assert_eq!(reply["result"]["content"]["answer"], "free text");
        }
        other => panic!("expected auto-accept, got {other:?}"),
    }
}

#[test]
fn clarify_batch_falls_back_and_clears_on_tool_end_or_cancel() {
    let mut translator = HermesAcpTranslator::default();
    translator.translate_incoming(&clarify_tool_call("bad", "not json"));
    let events = translator.translate_incoming(&elicitation_with(
        json!(1),
        "Other?",
        json!({"type": "string"}),
    ));
    assert_eq!(questions_of(&events).as_array().unwrap().len(), 1);
    reply_choice(&mut translator, "1", Some("ok"));

    translator.translate_incoming(&clarify_tool_call(
        "single",
        &json!({"questions": [{"question": BATCH_Q1}]}).to_string(),
    ));
    assert!(translator.clarify_batch.is_none());

    translator.translate_incoming(&clarify_tool_call("mismatch", &three_question_json()));
    let events = translator.translate_incoming(&elicitation_with(
        json!(2),
        "Unlisted?",
        json!({"type": "string"}),
    ));
    assert_eq!(questions_of(&events).as_array().unwrap().len(), 1);
    assert!(translator.clarify_batch.is_none());

    translator.translate_incoming(&clarify_tool_call("partial", &three_question_json()));
    translator.translate_incoming(&elicitation_with(
        json!(3),
        BATCH_Q1,
        json!({"type": "string", "enum": ["One", "Many"]}),
    ));
    translator.take_agent_requests();
    translator.clarify_reply(
        "3",
        &[aidp_agents::AgentAnswer {
            index: 0,
            question: BATCH_Q1.to_string(),
            labels: vec!["One".to_string()],
            note: None,
        }],
    );
    let unanswered = translator.translate_incoming(&elicitation_with(
        json!(4),
        BATCH_Q2,
        json!({"type": "string", "enum": ["Arrows", "Chips"]}),
    ));
    assert_eq!(questions_of(&unanswered)[0]["question"], BATCH_Q2);

    translator.translate_incoming(&clarify_tool_result("partial"));
    assert!(translator.clarify_batch.is_none());

    translator.translate_incoming(&clarify_tool_call("cancelled", &three_question_json()));
    assert!(translator.clarify_batch.is_some());
    translator.clear_clarify_batch();
    assert!(translator.clarify_batch.is_none());
}

#[test]
fn real_shape_clarify_batch_handles_escaped_accents_and_recommended_suffix() {
    let mut translator = HermesAcpTranslator::default();
    let raw_text = r#"{
  "questions": [
    {"question": "Pr\u00e9f\u00e9rence 1 ?", "choices": ["Option \u00e9", "Autre"]},
    {"question": "Th\u00e8me 2 ?", "choices": ["Clair", "Sombre"]},
    {"question": "D\u00e9tail 3 ?"}
  ]
}"#;
    assert!(raw_text.contains(r#"\u00e9"#));
    let tool_call = json!({
        "jsonrpc": "2.0",
        "method": "session/update",
        "params": {
            "sessionId": "s",
            "update": {
                "sessionUpdate": "tool_call",
                "toolCallId": "clarify-real-1",
                "title": "clarify: Test 1/3 : Pr\u{00e9}f\u{00e9}rence 1 ?",
                "content": [{
                    "type": "content",
                    "content": {"type": "text", "text": raw_text}
                }]
            }
        }
    });
    translator.translate_incoming(&tool_call);
    let q1 = "Pr\u{00e9}f\u{00e9}rence 1 ?";
    let q2 = "Th\u{00e8}me 2 ?";
    let q3 = "D\u{00e9}tail 3 ?";
    let events = translator.translate_incoming(&elicitation_with(
        json!(101),
        q1,
        json!({"type": "string", "enum": ["Option \u{00e9} (Recommended)", "Autre"]}),
    ));
    assert_eq!(events.len(), 1);
    let grouped = questions_of(&events);
    assert_eq!(grouped.as_array().unwrap().len(), 3);
    assert_eq!(grouped[0]["question"], q1);
    assert_eq!(grouped[1]["question"], q2);
    assert_eq!(grouped[2]["question"], q3);
    assert_eq!(grouped[0]["multiSelect"], false);
    assert_eq!(grouped[1]["multiSelect"], false);
    assert_eq!(grouped[2]["multiSelect"], false);
    let answers = vec![
        aidp_agents::AgentAnswer {
            index: 0,
            question: q1.to_string(),
            labels: vec!["Option \u{00e9}".to_string()],
            note: None,
        },
        aidp_agents::AgentAnswer {
            index: 1,
            question: q2.to_string(),
            labels: vec!["Clair".to_string()],
            note: None,
        },
        aidp_agents::AgentAnswer {
            index: 2,
            question: q3.to_string(),
            labels: vec!["Libre".to_string()],
            note: None,
        },
    ];
    let reply1 = translator.clarify_reply("101", &answers).unwrap();
    assert_eq!(reply1["id"], json!(101));
    assert_eq!(
        reply1["result"]["content"]["answer"],
        "Option \u{00e9} (Recommended)"
    );
    let events2 = translator.translate_incoming(&elicitation_with(
        json!(102),
        q2,
        json!({"type": "string", "enum": ["Clair (Recommended)", "Sombre"]}),
    ));
    assert!(events2.is_empty());
    match &translator.take_agent_requests()[1] {
        AcpAgentRequest::AutoAccept { reply } => {
            assert_eq!(reply["id"], json!(102));
            assert_eq!(reply["result"]["content"]["answer"], "Clair (Recommended)");
        }
        other => panic!("expected auto-accept, got {other:?}"),
    }
    let events3 =
        translator.translate_incoming(&elicitation_with(json!(103), q3, json!({"type": "string"})));
    assert!(events3.is_empty());
    match &translator.take_agent_requests()[0] {
        AcpAgentRequest::AutoAccept { reply } => {
            assert_eq!(reply["id"], json!(103));
            assert_eq!(reply["result"]["content"]["answer"], "Libre");
        }
        other => panic!("expected auto-accept, got {other:?}"),
    }
}

#[test]
fn an_option_holding_the_separator_is_not_cut_in_two() {
    let options = ["Oui, avec tests".to_string(), "Non".to_string()];
    let reply = ["Oui, avec tests, Non, autre".to_string()];
    assert_eq!(
        clean_labels(&reply, &options, true),
        ["Oui, avec tests", "Non", "autre"]
    );
}

#[test]
fn a_free_text_is_refused_by_a_card_that_only_takes_its_options() {
    let mut translator = HermesAcpTranslator::default();
    translator.translate_incoming(&json!({"jsonrpc": "2.0", "id": 0,
        "method": "session/request_permission",
        "params": {"toolCall": {"toolCallId": "clarify-1", "title": "Which one?"},
            "options": [{"optionId": "choice-0", "name": "Red", "kind": "allow_once"},
                        {"optionId": "skip", "name": "Skip", "kind": "reject_once"}]}}));
    let answer = |label: &str| {
        vec![aidp_agents::AgentAnswer {
            index: 0,
            question: String::new(),
            labels: vec![label.to_string()],
            note: None,
        }]
    };
    assert!(translator.refuses_answer("0", &answer("Blue")));
    assert!(!translator.refuses_answer("0", &answer("Red")));
    assert!(!translator.refuses_answer("0", &[]));
}

#[test]
fn a_wrongly_typed_field_keeps_the_update() {
    let mut translator = HermesAcpTranslator::default();
    let events = translator.translate_incoming(&json!({
        "method": "session/update",
        "params": {"update": {"sessionUpdate": "usage_update", "used": 12, "size": "many"}},
    }));
    assert_eq!(
        events,
        vec![AgentEvent::ContextUsage {
            tokens: 12,
            model: None,
            window: None,
        }]
    );
}
