use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use aidp_agents::models::constants::mcp::HUB_SERVER_NAME;
use aidp_agents::{
    AgentAnswer, AgentError, AgentEvent, AgentHandle, AgentImage, AgentProvider, AgentSpec,
    ExitReason, McpConfiguration, McpServerConfig, McpTransport, ModelChoice, PermissionMode,
    ProviderEntry,
};
use aidp_core::process_runner::{ProcessRunner, ProcessSpec, SpawnedChild};
use aidp_testkit::{EnvGuard, TempWorkspace};
use aidp_util::env::HERMES_HOME_ENV;
use serde_json::{json, Value};

use crate::hermes_provider::HermesProvider;
use crate::models::constants::hermes_acp::{JOINED_NOTICE, YOLO_ENV, YOLO_ENV_VALUE};
use crate::models::constants::hermes_launch::{HERMES_BIN_ENV, HERMES_EFFORTS};
use crate::models::constants::hermes_messages::{IMAGES_UNSUPPORTED_MESSAGE, INACTIVITY_MESSAGE};
use crate::models::enums::HermesTransport;
use aidp_util::env::HERMES_TRANSPORT_ENV;

const TOOL_CALL: &str = include_str!("../fixtures/hermes_acp/tool_call.jsonl");
const INTERRUPT: &str = include_str!("../fixtures/hermes_acp/interrupt.jsonl");
const ERROR: &str = include_str!("../fixtures/hermes_acp/error.jsonl");
const RESUME: &str = include_str!("../fixtures/hermes_acp/resume.jsonl");
const PERMISSION: &str = include_str!("../fixtures/hermes_acp/permission.jsonl");
const SESSION_ID: &str = "local-fde9e1eb1bd6ffacc2dd068f001e40a0456182cabc8ffe39ad9cb42dea075a13";
const MODEL: &str = "claude-haiku-5-5";
const WRONG_MODEL: &str = "claude-opus-9";
const PROVIDER_FLAG: &str = "--provider";
const PROVIDER: &str = "anthropic";
const PROMPT: &str = "Bonjour";
const METHOD_PROMPT: &str = "session/prompt";
const METHOD_CONFIG: &str = "session/set_config_option";
const WAIT: Duration = Duration::from_secs(5);
const STARTUP: Duration = Duration::from_secs(3);
const POLL: Duration = Duration::from_millis(5);
const KILLED_CODE: i32 = -1;

#[derive(Clone)]
struct Group {
    method: String,
    frames: Vec<Value>,
}

fn groups_of(source: &str) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    for line in source.lines() {
        let entry: Value = serde_json::from_str(line).unwrap();
        let frame = entry["frame"].clone();
        match (entry["dir"].as_str(), frame["method"].as_str()) {
            (Some("out"), Some(method)) => groups.push(Group {
                method: method.to_string(),
                frames: Vec::new(),
            }),
            (Some("in"), _) => {
                if let Some(group) = groups.last_mut() {
                    group.frames.push(frame);
                }
            }
            _ => {}
        }
    }
    groups
}

struct Script {
    groups: Mutex<Vec<Option<Group>>>,
    last_id: Mutex<u64>,
    sent: Mutex<Vec<Value>>,
    output: Mutex<Sender<Vec<u8>>>,
}

impl Script {
    fn respond(&self, frame: Value) {
        self.sent.lock().unwrap().push(frame.clone());
        let Some(method) = frame["method"].as_str() else {
            return;
        };
        let mut replies = Vec::new();
        if let Some(id) = frame["id"].as_u64() {
            *self.last_id.lock().unwrap() = id;
            replies.push(json!({"jsonrpc": "2.0", "id": id, "result": {}}));
        }
        let mut groups = self.groups.lock().unwrap();
        if let Some(slot) = groups
            .iter_mut()
            .find(|slot| slot.as_ref().is_some_and(|group| group.method == method))
        {
            replies = slot.take().unwrap().frames;
        }
        let last_id = *self.last_id.lock().unwrap();
        let output = self.output.lock().unwrap();
        for mut reply in replies {
            if reply.get("method").is_none() && reply.get("id").is_some() {
                reply["id"] = json!(last_id);
            }
            let _ = output.send(format!("{reply}\n").into_bytes());
        }
    }
}

struct Pipes {
    killed: Arc<AtomicBool>,
    closed: Arc<AtomicBool>,
    /// Writes to stdin block until the process is killed.
    stall: AtomicBool,
    /// The process survives the end of its input.
    stubborn: AtomicBool,
}

struct ChannelReader {
    input: Receiver<Vec<u8>>,
    buffer: Vec<u8>,
    pipes: Arc<Pipes>,
}

impl Read for ChannelReader {
    fn read(&mut self, target: &mut [u8]) -> std::io::Result<usize> {
        loop {
            if !self.buffer.is_empty() {
                let count = target.len().min(self.buffer.len());
                target[..count].copy_from_slice(&self.buffer[..count]);
                self.buffer.drain(..count);
                return Ok(count);
            }
            match self.input.recv_timeout(POLL) {
                Ok(bytes) => self.buffer = bytes,
                Err(_)
                    if self.pipes.killed.load(Ordering::SeqCst)
                        || (self.pipes.closed.load(Ordering::SeqCst)
                            && !self.pipes.stubborn.load(Ordering::SeqCst)) =>
                {
                    return Ok(0)
                }
                Err(_) => {}
            }
        }
    }
}

struct StdinSink {
    script: Arc<Script>,
    pending: Vec<u8>,
    pipes: Arc<Pipes>,
}

impl Write for StdinSink {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        while self.pipes.stall.load(Ordering::SeqCst) && !self.pipes.killed.load(Ordering::SeqCst) {
            std::thread::sleep(POLL);
        }
        self.pending.extend_from_slice(bytes);
        while let Some(end) = self.pending.iter().position(|byte| *byte == b'\n') {
            let line: Vec<u8> = self.pending.drain(..=end).collect();
            self.script
                .respond(serde_json::from_slice(&line).expect("a JSON frame"));
        }
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Drop for StdinSink {
    fn drop(&mut self) {
        self.pipes.closed.store(true, Ordering::SeqCst);
    }
}

struct FakeChild {
    stdout: Option<Box<dyn Read + Send>>,
    stdin: Option<Box<dyn Write + Send>>,
    pipes: Arc<Pipes>,
    kills: Arc<AtomicUsize>,
}

impl SpawnedChild for FakeChild {
    fn take_stdout(&mut self) -> Option<Box<dyn Read + Send>> {
        self.stdout.take()
    }
    fn take_stdin(&mut self) -> Option<Box<dyn Write + Send>> {
        self.stdin.take()
    }
    fn id(&self) -> Option<u32> {
        None
    }
    fn wait(&mut self) -> std::io::Result<i32> {
        Ok(0)
    }
    fn try_wait(&mut self) -> std::io::Result<Option<i32>> {
        if self.pipes.killed.load(Ordering::SeqCst) {
            return Ok(Some(KILLED_CODE));
        }
        let ended =
            self.pipes.closed.load(Ordering::SeqCst) && !self.pipes.stubborn.load(Ordering::SeqCst);
        Ok(ended.then_some(0))
    }
    fn kill(&mut self) -> std::io::Result<()> {
        self.kills.fetch_add(1, Ordering::SeqCst);
        self.pipes.killed.store(true, Ordering::SeqCst);
        Ok(())
    }
}

struct FakeRunner {
    script: Arc<Script>,
    input: Mutex<Option<Receiver<Vec<u8>>>>,
    specs: Mutex<Vec<ProcessSpec>>,
    kills: Arc<AtomicUsize>,
    pipes: Mutex<Option<Arc<Pipes>>>,
}

impl ProcessRunner for FakeRunner {
    fn output(&self, _spec: &ProcessSpec) -> std::io::Result<std::process::Output> {
        Err(std::io::Error::other("output is not used by sessions"))
    }

    fn spawn(&self, spec: &ProcessSpec) -> std::io::Result<Box<dyn SpawnedChild>> {
        self.specs.lock().unwrap().push(spec.clone());
        let pipes = Arc::new(Pipes {
            killed: Arc::new(AtomicBool::new(false)),
            closed: Arc::new(AtomicBool::new(false)),
            stall: AtomicBool::new(false),
            stubborn: AtomicBool::new(false),
        });
        *self.pipes.lock().unwrap() = Some(pipes.clone());
        let input = self.input.lock().unwrap().take().expect("one process");
        Ok(Box::new(FakeChild {
            stdout: Some(Box::new(ChannelReader {
                input,
                buffer: Vec::new(),
                pipes: pipes.clone(),
            })),
            stdin: Some(Box::new(StdinSink {
                script: self.script.clone(),
                pending: Vec::new(),
                pipes: pipes.clone(),
            })),
            pipes,
            kills: self.kills.clone(),
        }))
    }
}

struct Acp {
    result: Result<AgentHandle, AgentError>,
    runner: Arc<FakeRunner>,
    _workspace: TempWorkspace,
    _guard: EnvGuard,
}

impl Acp {
    fn handle(&mut self) -> &mut AgentHandle {
        self.result.as_mut().expect("a started session")
    }

    fn sent(&self) -> Vec<Value> {
        self.runner.script.sent.lock().unwrap().clone()
    }

    fn methods(&self) -> Vec<String> {
        self.sent()
            .iter()
            .filter_map(|frame| frame["method"].as_str().map(str::to_string))
            .collect()
    }
}

fn start(tag: &str, groups: Vec<Group>, spec: AgentSpec, entry_args: &[&str]) -> Acp {
    start_timed(tag, groups, spec, entry_args, (STARTUP, STARTUP))
}

fn start_timed(
    tag: &str,
    groups: Vec<Group>,
    spec: AgentSpec,
    entry_args: &[&str],
    timeouts: (Duration, Duration),
) -> Acp {
    let entry = ProviderEntry {
        args: entry_args.iter().map(ToString::to_string).collect(),
        catalog: vec![ModelChoice::new(MODEL, &HERMES_EFFORTS)],
        ..ProviderEntry::default()
    };
    start_entry(tag, groups, spec, &entry, timeouts)
}

fn start_entry(
    tag: &str,
    groups: Vec<Group>,
    spec: AgentSpec,
    entry: &ProviderEntry,
    timeouts: (Duration, Duration),
) -> Acp {
    let workspace = TempWorkspace::new(tag);
    let binary = workspace.child("hermes-stub");
    std::fs::write(&binary, "").unwrap();
    let guard = EnvGuard::with(&[
        (HERMES_BIN_ENV, Some(binary.to_str().unwrap())),
        (HERMES_TRANSPORT_ENV, Some("ACP")),
    ]);
    let (output, input) = mpsc::channel();
    let runner = Arc::new(FakeRunner {
        script: Arc::new(Script {
            groups: Mutex::new(groups.into_iter().map(Some).collect()),
            last_id: Mutex::new(0),
            sent: Mutex::new(Vec::new()),
            output: Mutex::new(output),
        }),
        input: Mutex::new(Some(input)),
        specs: Mutex::new(Vec::new()),
        kills: Arc::new(AtomicUsize::new(0)),
        pipes: Mutex::new(None),
    });
    let mut provider = HermesProvider::new(runner.clone(), "hermes", "hermes", entry)
        .with_timeouts(timeouts.0, timeouts.1);
    provider.cli.probe = |_, _, _| None;
    let result = provider.start(spec);
    Acp {
        result,
        runner,
        _workspace: workspace,
        _guard: guard,
    }
}

fn spec_with(model: Option<&str>) -> AgentSpec {
    AgentSpec {
        work_dir: PathBuf::from("."),
        permission_mode: PermissionMode::Bypass,
        model: model.map(str::to_string),
        ..AgentSpec::default()
    }
}

fn until(events: &Receiver<AgentEvent>, done: impl Fn(&AgentEvent) -> bool) -> Vec<AgentEvent> {
    let deadline = Instant::now() + WAIT;
    let mut seen = Vec::new();
    while Instant::now() < deadline {
        if let Ok(event) = events.recv_timeout(POLL) {
            let stop = done(&event);
            seen.push(event);
            if stop {
                return seen;
            }
        }
    }
    panic!("timed out; seen so far: {seen:?}");
}

fn turn_ended(event: &AgentEvent) -> bool {
    matches!(event, AgentEvent::TurnEnded { .. })
}

fn session_started(event: &AgentEvent) -> bool {
    matches!(event, AgentEvent::SessionStarted { .. })
}

/// The error turn a failed handshake reports, after which the session is gone and failed.
fn handshake_failure(acp: &mut Acp) -> String {
    let events = acp.handle().take_events();
    let seen = until(&events, exited);
    assert!(matches!(
        seen.last(),
        Some(AgentEvent::Exited {
            reason: ExitReason::Failed,
            ..
        })
    ));
    assert!(!seen.iter().any(session_started));
    seen.iter()
        .find_map(|event| match event {
            AgentEvent::TurnEnded {
                is_error: true,
                result,
                ..
            } => Some(result.clone()),
            _ => None,
        })
        .expect("an error turn")
}

fn without_prompt(groups: Vec<Group>) -> Vec<Group> {
    groups
        .into_iter()
        .filter(|group| group.method != METHOD_PROMPT)
        .collect()
}

#[test]
fn a_new_session_runs_acp_with_the_model_and_the_session_edit_policy() {
    let mut acp = start(
        "hermes_acp_new",
        groups_of(TOOL_CALL),
        spec_with(Some(MODEL)),
        &[PROVIDER_FLAG, PROVIDER],
    );
    let events = acp.handle().take_events();
    let started = until(&events, |event| {
        matches!(event, AgentEvent::SessionStarted { .. })
    });
    assert!(matches!(started.last(), Some(AgentEvent::SessionStarted {
        provider_session_id: Some(id), model: Some(model), ..
    }) if id == SESSION_ID && model == MODEL));
    let spec = acp.runner.specs.lock().unwrap()[0].clone();
    assert_eq!(spec.args, vec!["acp".to_string()]);
    assert_eq!(
        spec.envs.get(YOLO_ENV).map(String::as_str),
        Some(YOLO_ENV_VALUE)
    );
    assert_eq!(
        acp.methods(),
        ["initialize", "session/new", METHOD_CONFIG, METHOD_CONFIG]
    );
    let sent = acp.sent();
    assert_eq!(sent[2]["params"]["configId"], "model");
    assert_eq!(sent[2]["params"]["value"], format!("{PROVIDER}:{MODEL}"));
    assert_eq!(sent[2]["params"]["sessionId"], SESSION_ID);
    assert_eq!(sent[3]["params"]["configId"], "edit_approval_policy");
    assert_eq!(sent[3]["params"]["value"], "session");
}

/// One Hermes gateway serves every session with the environment of the launch that started it.
#[test]
fn the_variables_of_one_session_never_reach_the_shared_gateway() {
    let mut spec = spec_with(Some(MODEL));
    spec.env = [
        "AIDP_RUN",
        "AIDP_STAGE",
        "AIDP_AUTONOMOUS",
        "AIDP_HEADLESS_SESSION",
        "AIDP_ALLOWED_PUSH_BRANCH",
        "AIDP_AUTO_APPROVE_GATES",
        "AIDP_BIN",
    ]
    .map(|name| (name.to_string(), "1".to_string()))
    .into();
    let acp = start(
        "hermes_acp_session_env",
        groups_of(TOOL_CALL),
        spec,
        &[PROVIDER_FLAG, PROVIDER],
    );
    let envs = acp.runner.specs.lock().unwrap()[0].envs.clone();
    let aidp: Vec<_> = envs
        .keys()
        .filter(|name| name.starts_with("AIDP_"))
        .collect();
    assert_eq!(aidp, ["AIDP_BIN"]);
}

#[test]
fn a_model_hermes_replaces_ends_the_session_failed() {
    let mut acp = start(
        "hermes_acp_mismatch",
        groups_of(TOOL_CALL),
        spec_with(Some(WRONG_MODEL)),
        &[PROVIDER_FLAG, PROVIDER],
    );
    let message = handshake_failure(&mut acp);
    assert!(message.contains(WRONG_MODEL) && message.contains(MODEL));
    assert_eq!(acp.runner.kills.load(Ordering::SeqCst), 1);
}

#[test]
fn a_resumed_session_loads_the_provider_session_without_replaying_history() {
    let mut spec = spec_with(None);
    spec.resume_session_id = Some(SESSION_ID.to_string());
    let mut acp = start("hermes_acp_resume", groups_of(RESUME), spec, &[]);
    let events = acp.handle().take_events();
    let seen = until(&events, |event| {
        matches!(event, AgentEvent::SessionStarted { .. })
    });
    assert!(!seen
        .iter()
        .any(|event| matches!(event, AgentEvent::Text { .. } | AgentEvent::Thinking { .. })));
    let sent = acp.sent();
    assert_eq!(sent[1]["method"], "session/load");
    assert_eq!(sent[1]["params"]["sessionId"], SESSION_ID);
}

#[test]
fn a_prompt_runs_a_turn_and_the_session_stays_open() {
    let mut acp = start(
        "hermes_acp_prompt",
        groups_of(TOOL_CALL),
        spec_with(Some(MODEL)),
        &[PROVIDER_FLAG, PROVIDER],
    );
    let events = acp.handle().take_events();
    acp.handle().send_prompt(PROMPT).unwrap();
    let seen = until(&events, turn_ended);
    assert!(matches!(seen.last(), Some(AgentEvent::TurnEnded {
        is_error: false, result, ..
    }) if result == "secret"));
    let prompt = acp.sent().pop().unwrap();
    assert_eq!(prompt["method"], METHOD_PROMPT);
    assert_eq!(prompt["params"]["prompt"][0]["text"], PROMPT);
    assert!(events.recv_timeout(Duration::from_millis(200)).is_err());
}

fn picture() -> AgentImage {
    AgentImage {
        media_type: "image/png".to_string(),
        data_base64: "aGk=".to_string(),
    }
}

#[test]
fn an_image_goes_out_as_an_acp_image_block_when_hermes_accepts_images() {
    let mut acp = start(
        "hermes_acp_image",
        groups_of(TOOL_CALL),
        spec_with(Some(MODEL)),
        &[PROVIDER_FLAG, PROVIDER],
    );
    let events = acp.handle().take_events();
    acp.handle().send_message(PROMPT, &[picture()]).unwrap();
    until(&events, turn_ended);
    let prompt = acp.sent().pop().unwrap();
    assert_eq!(prompt["method"], METHOD_PROMPT);
    assert_eq!(prompt["params"]["prompt"][0]["type"], "text");
    assert_eq!(
        prompt["params"]["prompt"][1],
        json!({"type": "image", "mimeType": "image/png", "data": "aGk="})
    );
}

#[test]
fn an_image_is_refused_when_hermes_does_not_announce_image_prompts() {
    let mut groups = groups_of(TOOL_CALL);
    groups[0].frames[0]["result"]["agentCapabilities"]["promptCapabilities"]["image"] =
        json!(false);
    let mut acp = start(
        "hermes_acp_no_image",
        groups,
        spec_with(Some(MODEL)),
        &[PROVIDER_FLAG, PROVIDER],
    );
    let events = acp.handle().take_events();
    until(&events, session_started);
    match acp.handle().send_message(PROMPT, &[picture()]) {
        Err(error) => assert!(matches!(error, AgentError::InvalidReply(_))),
        Ok(()) => {
            let seen = until(&events, turn_ended);
            assert!(seen.iter().any(|event| matches!(
                event,
                AgentEvent::TurnEnded {
                    is_error: true,
                    result,
                    ..
                } if result == IMAGES_UNSUPPORTED_MESSAGE
            )));
        }
    }
    assert!(!acp.methods().contains(&METHOD_PROMPT.to_string()));
}
#[test]
fn an_interrupt_cancels_the_turn_without_killing_the_process() {
    let mut groups = without_prompt(groups_of(TOOL_CALL));
    groups.extend(groups_of(INTERRUPT));
    let mut acp = start(
        "hermes_acp_interrupt",
        groups,
        spec_with(Some(MODEL)),
        &[PROVIDER_FLAG, PROVIDER],
    );
    let events = acp.handle().take_events();
    acp.handle().send_prompt(PROMPT).unwrap();
    until(&events, |event| matches!(event, AgentEvent::Text { .. }));
    acp.handle().interrupt().unwrap();
    let seen = until(&events, turn_ended);
    assert!(matches!(seen.last(), Some(AgentEvent::TurnEnded {
        is_error: false, subtype: Some(subtype), ..
    }) if subtype == "interrupted"));
    let cancel = acp.sent().pop().unwrap();
    assert_eq!(cancel["method"], "session/cancel");
    assert!(cancel.get("id").is_none());
    assert_eq!(acp.runner.kills.load(Ordering::SeqCst), 0);
}

#[test]
fn an_interrupt_ignored_by_hermes_kills_the_process() {
    let mut acp = start(
        "hermes_acp_interrupt_ignored",
        silent_prompt(groups_of(TOOL_CALL)),
        spec_with(Some(MODEL)),
        &[PROVIDER_FLAG, PROVIDER],
    );
    let events = acp.handle().take_events();
    acp.handle().send_prompt(PROMPT).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while !acp.methods().iter().any(|method| method == METHOD_PROMPT) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    acp.handle().interrupt().unwrap();
    assert!(acp.runner.kills.load(Ordering::SeqCst) >= 1);
    until(&events, exited);
}

const FOLLOW_UP: &str = "also this";
const REPLY: &str = "done";

fn agent_text(text: &str) -> Value {
    json!({"jsonrpc": "2.0", "method": "session/update", "params": {"update": {
        "sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": text}}}})
}

fn prompt_done(id: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}})
}

/// A session whose first prompt stays open and whose second one gets `frames`; the prompt ids.
fn joined_turn(tag: &str, frames: Vec<Value>) -> (Acp, Receiver<AgentEvent>, Vec<u64>) {
    let mut groups = silent_prompt(groups_of(TOOL_CALL));
    groups.push(Group {
        method: METHOD_PROMPT.to_string(),
        frames,
    });
    let mut acp = start(
        tag,
        groups,
        spec_with(Some(MODEL)),
        &[PROVIDER_FLAG, PROVIDER],
    );
    let events = acp.handle().take_events();
    until(&events, session_started);
    acp.handle().send_prompt(PROMPT).unwrap();
    reply_wait(&acp, |acp| {
        acp.methods().contains(&METHOD_PROMPT.to_string())
    });
    acp.handle().send_message(FOLLOW_UP, &[]).unwrap();
    let ids = acp
        .sent()
        .iter()
        .filter(|frame| frame["method"] == METHOD_PROMPT)
        .filter_map(|frame| frame["id"].as_u64())
        .collect();
    (acp, events, ids)
}

#[test]
fn a_message_sent_during_a_turn_joins_it_and_the_turn_ends_once() {
    let (mut acp, events, ids) = joined_turn(
        "hermes_acp_joined",
        vec![agent_text(JOINED_NOTICE), prompt_done(0)],
    );
    assert_eq!(ids.len(), 2);
    assert!(matches!(
        acp.handle().send_message(FOLLOW_UP, &[picture()]),
        Err(AgentError::Busy(_))
    ));
    push(&acp, &agent_text(REPLY));
    push(&acp, &prompt_done(ids[0]));
    let seen = until(&events, turn_ended);
    assert!(!seen
        .iter()
        .any(|event| matches!(event, AgentEvent::Text { text } if text == JOINED_NOTICE)));
    assert!(
        matches!(seen.last(), Some(AgentEvent::TurnEnded { is_error: false, result, .. }) if result == REPLY)
    );
    assert!(events.recv_timeout(Duration::from_millis(200)).is_err());
}

/// Hermes may finish the first turn just before the message lands: the message then runs its own.
#[test]
fn a_message_that_missed_the_turn_keeps_the_session_working_until_its_own_reply() {
    let (acp, events, ids) = joined_turn("hermes_acp_missed", Vec::new());
    push(&acp, &prompt_done(ids[0]));
    push(&acp, &agent_text(REPLY));
    let seen = until(&events, |event| matches!(event, AgentEvent::Text { .. }));
    assert!(!seen.iter().any(turn_ended));
    push(&acp, &prompt_done(ids[1]));
    until(&events, turn_ended);
}

#[test]
fn an_edit_permission_is_accepted_once_on_the_wire() {
    let mut acp = start(
        "hermes_acp_permission",
        groups_of(PERMISSION),
        spec_with(Some(MODEL)),
        &[PROVIDER_FLAG, PROVIDER],
    );
    let events = acp.handle().take_events();
    acp.handle().send_prompt(PROMPT).unwrap();
    until(&events, turn_ended);
    let reply = acp
        .sent()
        .into_iter()
        .find(|frame| frame["id"] == 0 && frame.get("method").is_none())
        .expect("the permission reply");
    assert_eq!(reply["result"]["outcome"]["outcome"], "selected");
    assert_eq!(reply["result"]["outcome"]["optionId"], "allow_once");
}

#[test]
fn closing_the_input_of_an_idle_session_completes_it() {
    let mut acp = start(
        "hermes_acp_close",
        groups_of(TOOL_CALL),
        spec_with(Some(MODEL)),
        &[PROVIDER_FLAG, PROVIDER],
    );
    acp.handle().close_input().unwrap();
    assert_eq!(acp.handle().wait().unwrap(), ExitReason::Completed);
}

#[test]
fn the_transport_follows_the_environment_value() {
    assert_eq!(HermesTransport::parse(Some("acp")), HermesTransport::Acp);
    assert_eq!(HermesTransport::parse(Some(" ACP ")), HermesTransport::Acp);
    assert_eq!(
        HermesTransport::parse(Some("Stream-JSON")),
        HermesTransport::StreamJson
    );
    assert_eq!(HermesTransport::parse(Some("other")), HermesTransport::Acp);
    assert_eq!(HermesTransport::parse(None), HermesTransport::Acp);
}

fn silent_prompt(groups: Vec<Group>) -> Vec<Group> {
    let mut groups = without_prompt(groups);
    groups.push(Group {
        method: METHOD_PROMPT.to_string(),
        frames: Vec::new(),
    });
    groups
}

fn exited(event: &AgentEvent) -> bool {
    matches!(event, AgentEvent::Exited { .. })
}

#[test]
fn a_silent_prompt_is_failed_and_killed_after_the_inactivity_timeout() {
    let mut acp = start_timed(
        "hermes_acp_inactive",
        silent_prompt(groups_of(TOOL_CALL)),
        spec_with(Some(MODEL)),
        &[PROVIDER_FLAG, PROVIDER],
        (STARTUP, Duration::from_millis(300)),
    );
    let events = acp.handle().take_events();
    acp.handle().send_prompt(PROMPT).unwrap();
    let seen = until(&events, exited);
    assert!(seen
        .iter()
        .any(|event| matches!(event, AgentEvent::TurnEnded {
        is_error: true, result, ..
    } if result == INACTIVITY_MESSAGE)));
    assert!(matches!(
        seen.last(),
        Some(AgentEvent::Exited {
            reason: ExitReason::Failed,
            ..
        })
    ));
    assert!(acp.runner.kills.load(Ordering::SeqCst) >= 1);
}

#[test]
fn the_process_dying_mid_prompt_ends_the_turn_in_error_and_the_session_failed() {
    let mut acp = start(
        "hermes_acp_eof",
        silent_prompt(groups_of(TOOL_CALL)),
        spec_with(Some(MODEL)),
        &[PROVIDER_FLAG, PROVIDER],
    );
    let events = acp.handle().take_events();
    until(&events, session_started);
    acp.handle().send_prompt(PROMPT).unwrap();
    let pipes = acp.runner.pipes.lock().unwrap().clone().unwrap();
    pipes.killed.store(true, Ordering::SeqCst);
    let seen = until(&events, exited);
    assert!(seen
        .iter()
        .any(|event| matches!(event, AgentEvent::TurnEnded { is_error: true, .. })));
    assert!(matches!(
        seen.last(),
        Some(AgentEvent::Exited {
            reason: ExitReason::Failed,
            ..
        })
    ));
    assert_eq!(acp.runner.kills.load(Ordering::SeqCst), 0);
}

fn clarify_request(id: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "session/request_permission",
        "params": {"toolCall": {"toolCallId": "clarify-1", "title": "Which one?"},
            "options": [{"optionId": "choice-0", "name": "Red", "kind": "allow_once"},
                        {"optionId": "skip", "name": "Skip", "kind": "reject_once"}]}})
}

fn push(acp: &Acp, frame: &Value) {
    let output = acp.runner.script.output.lock().unwrap();
    output
        .send(
            format!(
                "{frame}
"
            )
            .into_bytes(),
        )
        .unwrap();
}

fn reply_wait(acp: &Acp, done: impl Fn(&Acp) -> bool) {
    let deadline = Instant::now() + WAIT;
    while !done(acp) {
        assert!(Instant::now() < deadline, "condition not reached");
        std::thread::sleep(POLL);
    }
}

fn reply_to(acp: &Acp, id: u64) -> Value {
    let deadline = Instant::now() + WAIT;
    loop {
        if let Some(frame) = acp
            .sent()
            .into_iter()
            .find(|frame| frame["id"] == id && frame.get("method").is_none())
        {
            return frame;
        }
        assert!(Instant::now() < deadline, "no reply to request {id}");
        std::thread::sleep(POLL);
    }
}

#[test]
fn a_clarify_card_is_answered_with_the_chosen_option_or_skipped() {
    let mut acp = start(
        "hermes_acp_clarify",
        groups_of(TOOL_CALL),
        spec_with(Some(MODEL)),
        &[PROVIDER_FLAG, PROVIDER],
    );
    let events = acp.handle().take_events();
    push(&acp, &clarify_request(0));
    let seen = until(&events, |event| {
        matches!(event, AgentEvent::Question { .. })
    });
    assert!(matches!(seen.last(), Some(AgentEvent::Question { id, .. }) if id == "0"));
    let answer = AgentAnswer {
        index: 0,
        question: String::new(),
        labels: vec!["Red".to_string()],
        note: None,
    };
    acp.handle().answer_question("0", &[answer]).unwrap();
    assert_eq!(
        reply_to(&acp, 0)["result"]["outcome"]["optionId"],
        "choice-0"
    );
    push(&acp, &clarify_request(1));
    until(&events, |event| {
        matches!(event, AgentEvent::Question { .. })
    });
    acp.handle().answer_question("1", &[]).unwrap();
    assert_eq!(reply_to(&acp, 1)["result"]["outcome"]["optionId"], "skip");
}

#[test]
fn the_effort_is_set_when_the_spec_asks_for_one() {
    let mut spec = spec_with(Some(MODEL));
    spec.effort = Some("low".to_string());
    let mut acp = start(
        "hermes_acp_effort",
        groups_of(TOOL_CALL),
        spec,
        &[PROVIDER_FLAG, PROVIDER],
    );
    until(&acp.handle().take_events(), session_started);
    assert!(acp.sent().iter().any(|frame| {
        frame["params"]["configId"] == "reasoning_effort" && frame["params"]["value"] == "low"
    }));
}

fn with_replaced(groups: Vec<Group>, method: &str, frames: Vec<Value>) -> Vec<Group> {
    groups
        .into_iter()
        .map(|group| {
            if group.method == method {
                Group {
                    method: group.method,
                    frames: frames.clone(),
                }
            } else {
                group
            }
        })
        .collect()
}

fn error_frame() -> Value {
    json!({"jsonrpc": "2.0", "id": 0, "error": {"code": -32603, "message": "Internal error",
        "data": {"details": "not_found"}}})
}

#[test]
fn an_error_reply_during_the_handshake_ends_the_session_failed() {
    for method in ["session/load", "session/new", METHOD_CONFIG] {
        let mut spec = spec_with(Some(MODEL));
        if method == "session/load" {
            spec.resume_session_id = Some(SESSION_ID.to_string());
        }
        let source = if method == "session/load" {
            RESUME
        } else {
            TOOL_CALL
        };
        let groups = with_replaced(groups_of(source), method, vec![error_frame()]);
        let mut acp = start("hermes_acp_error", groups, spec, &[PROVIDER_FLAG, PROVIDER]);
        let message = handshake_failure(&mut acp);
        assert!(
            message.contains("not_found") && message.contains(method),
            "{message}"
        );
        assert_eq!(acp.runner.kills.load(Ordering::SeqCst), 1);
    }
}

#[test]
fn a_config_update_to_another_model_after_the_set_ends_the_session() {
    let mut groups = groups_of(TOOL_CALL);
    let update = json!({"jsonrpc": "2.0", "method": "session/update", "params": {
        "sessionId": SESSION_ID, "update": {"sessionUpdate": "config_option_update",
            "configOptions": [{"id": "model", "currentValue": "anthropic:other-model"}]}}});
    let model_group = groups
        .iter_mut()
        .rfind(|group| group.method == METHOD_CONFIG)
        .unwrap();
    model_group.frames.push(update);
    let mut acp = start(
        "hermes_acp_late_update",
        groups,
        spec_with(Some(MODEL)),
        &[PROVIDER_FLAG, PROVIDER],
    );
    let events = acp.handle().take_events();
    let seen = until(&events, exited);
    assert!(seen
        .iter()
        .any(|event| matches!(event, AgentEvent::TurnEnded {
        is_error: true, result, ..
    } if result.contains(MODEL) && result.contains("other-model"))));
    assert_eq!(acp.runner.kills.load(Ordering::SeqCst), 1);
}

#[test]
fn a_cancel_does_not_wait_for_a_busy_writer() {
    let mut acp = start(
        "hermes_acp_busy_writer",
        silent_prompt(groups_of(TOOL_CALL)),
        spec_with(Some(MODEL)),
        &[PROVIDER_FLAG, PROVIDER],
    );
    let events = acp.handle().take_events();
    until(&events, session_started);
    acp.handle().send_prompt(PROMPT).unwrap();
    let pipes = acp.runner.pipes.lock().unwrap().clone().unwrap();
    pipes.stall.store(true, Ordering::SeqCst);
    let started_handle = std::mem::replace(&mut acp.result, Err(AgentError::UnsupportedControl));
    let (_events, control) = started_handle.expect("a started session").split();
    let started = Instant::now();
    std::thread::scope(|scope| {
        scope.spawn(|| {
            let _ = control.interrupt();
        });
        std::thread::sleep(Duration::from_millis(150));
        control.cancel().unwrap();
    });
    assert!(started.elapsed() < Duration::from_secs(3));
    assert_eq!(acp.runner.kills.load(Ordering::SeqCst), 1);
}

#[test]
fn a_process_that_survives_its_closed_input_is_killed_and_the_wait_returns() {
    let mut acp = start(
        "hermes_acp_stubborn",
        groups_of(TOOL_CALL),
        spec_with(Some(MODEL)),
        &[PROVIDER_FLAG, PROVIDER],
    );
    let pipes = acp.runner.pipes.lock().unwrap().clone().unwrap();
    pipes.stubborn.store(true, Ordering::SeqCst);
    let events = acp.handle().take_events();
    acp.handle().close_input().unwrap();
    acp.handle().wait().unwrap();
    assert_eq!(acp.runner.kills.load(Ordering::SeqCst), 1);
    let exited = until(&events, |event| matches!(event, AgentEvent::Exited { .. }));
    assert!(matches!(
        exited.last(),
        Some(AgentEvent::Exited {
            code: Some(0),
            reason: ExitReason::Completed
        })
    ));
}

const KEY_VALUE: &str = "sk-hermes-0123456789";

#[test]
fn a_provider_secret_in_an_error_reply_is_redacted_in_the_failure() {
    let entry = ProviderEntry {
        env: [("HERMES_API_KEY".to_string(), KEY_VALUE.to_string())].into(),
        ..ProviderEntry::default()
    };
    let leaking = json!({"jsonrpc": "2.0", "id": 0, "error": {"code": -32603,
        "message": format!("bad key {KEY_VALUE}")}});
    let groups = with_replaced(groups_of(TOOL_CALL), "session/new", vec![leaking]);
    let mut acp = start_entry(
        "hermes_acp_secret",
        groups,
        spec_with(None),
        &entry,
        (STARTUP, STARTUP),
    );
    let message = handshake_failure(&mut acp);
    assert!(!message.contains(KEY_VALUE), "{message}");
    assert!(message.contains("bad key <redacted>"), "{message}");
}

#[test]
fn start_returns_before_the_handshake_and_a_message_sent_meanwhile_goes_out_after_it() {
    let mut groups = without_prompt(groups_of(TOOL_CALL));
    let prompt = groups_of(TOOL_CALL)
        .into_iter()
        .find(|group| group.method == METHOD_PROMPT)
        .unwrap();
    groups.push(prompt);
    let groups = with_replaced(groups, "initialize", Vec::new());
    let mut acp = start(
        "hermes_acp_lazy",
        groups,
        spec_with(Some(MODEL)),
        &[PROVIDER_FLAG, PROVIDER],
    );
    assert!(acp.result.is_ok());
    let events = acp.handle().take_events();
    acp.handle().send_prompt(PROMPT).unwrap();
    assert!(matches!(
        acp.handle().send_prompt(PROMPT),
        Err(AgentError::Busy(_))
    ));
    reply_wait(&acp, |acp| acp.methods() == ["initialize"]);
    assert_eq!(acp.methods(), ["initialize"]);
    push(&acp, &json!({"jsonrpc": "2.0", "id": 1, "result": {}}));
    let seen = until(&events, turn_ended);
    assert!(
        session_started(&seen[seen.len().saturating_sub(10)..][0])
            || seen.iter().any(session_started)
    );
    assert_eq!(
        acp.methods().last().map(String::as_str),
        Some(METHOD_PROMPT)
    );
    assert!(
        acp.sent()
            .iter()
            .filter(|frame| frame["method"] == METHOD_PROMPT)
            .count()
            == 1
    );
}

#[test]
fn a_silent_model_fallback_ends_the_turn_in_error_and_the_session_failed() {
    let mut acp = start(
        "hermes_acp_fallback",
        groups_of(ERROR),
        spec_with(Some("modele-inexistant-xyz")),
        &[PROVIDER_FLAG, PROVIDER],
    );
    let events = acp.handle().take_events();
    until(&events, session_started);
    acp.handle().send_prompt(PROMPT).unwrap();
    let seen = until(&events, exited);
    let ends: Vec<&AgentEvent> = seen.iter().filter(|event| turn_ended(event)).collect();
    assert_eq!(ends.len(), 1, "{seen:?}");
    assert!(matches!(ends[0], AgentEvent::TurnEnded {
        is_error: true, subtype: Some(subtype), result, ..
    } if subtype == "error"
        && result == "Hermes replaced model modele-inexistant-xyz with claude-sonnet-5-5"));
    assert!(matches!(
        seen.last(),
        Some(AgentEvent::Exited {
            reason: ExitReason::Failed,
            ..
        })
    ));
    assert_eq!(acp.runner.kills.load(Ordering::SeqCst), 1);
}

#[test]
fn the_model_is_set_with_the_picker_value_of_the_entry_provider() {
    let picked = "antigravity-subscription-directsdk:claude-haiku-5-5";
    let mut groups = groups_of(TOOL_CALL);
    let new_group = groups
        .iter_mut()
        .find(|group| group.method == "session/new")
        .unwrap();
    for frame in &mut new_group.frames {
        if frame["result"]["configOptions"].is_array() {
            frame["result"]["configOptions"][1]["options"] =
                json!([{"name": "x", "value": picked}]);
        }
    }
    let mut acp = start(
        "hermes_acp_picker",
        groups,
        spec_with(Some(MODEL)),
        &[PROVIDER_FLAG, "antigravity"],
    );
    until(&acp.handle().take_events(), session_started);
    assert_eq!(acp.sent()[2]["params"]["value"], picked);
}

#[test]
fn a_direct_http_server_is_declared_and_shared_variables_stay_with_the_hub() {
    let server =
        |name: &str, transport, url: Option<&str>, command: Option<&str>| McpServerConfig {
            name: name.to_string(),
            transport,
            url: url.map(str::to_string),
            headers: url
                .map(|_| BTreeMap::from([("Authorization".to_string(), "token".to_string())]))
                .unwrap_or_default(),
            command: command.map(str::to_string),
            args: Vec::new(),
            env: BTreeMap::new(),
        };
    let configuration = McpConfiguration {
        servers: vec![
            server(
                "web",
                McpTransport::Http,
                Some("https://example.test"),
                None,
            ),
            server("local", McpTransport::Stdio, None, Some("node")),
            server(HUB_SERVER_NAME, McpTransport::Stdio, None, Some("aidp")),
        ],
        environment: BTreeMap::new(),
    };
    let shared = BTreeMap::from([("KEY".to_string(), "value".to_string())]);

    let sent = serde_json::to_value(super::acp_servers(&configuration, &shared).unwrap()).unwrap();

    assert_eq!(
        sent,
        json!([
            {"type": "http", "name": "web", "url": "https://example.test",
             "headers": [{"name": "Authorization", "value": "token"}]},
            {"name": "local", "command": "node", "args": [], "env": []},
            {"name": "hub", "command": "aidp", "args": [],
             "env": [{"name": "KEY", "value": "value"}]},
        ])
    );
}

const TREE_SCHEMA: &str =
    "CREATE TABLE sessions (id TEXT PRIMARY KEY, parent_session_id TEXT, model TEXT, \
    billing_provider TEXT, input_tokens INTEGER, output_tokens INTEGER, cache_read_tokens INTEGER, \
    cache_write_tokens INTEGER, reasoning_tokens INTEGER, estimated_cost_usd REAL)";

fn spend(database: &std::path::Path, input: u32, cost: f64) {
    rusqlite::Connection::open(database)
        .unwrap()
        .execute(
            "INSERT OR REPLACE INTO sessions VALUES (?1, NULL, 'unpriced', 'anthropic', ?2, 0, 0, 0, 0, ?3)",
            rusqlite::params![SESSION_ID, input, cost],
        )
        .unwrap();
}

/// A resumed session on a state database that already holds 100 input tokens and 5 dollars.
fn resumed_with_history(tag: &str, groups: Vec<Group>) -> (Acp, PathBuf, TempWorkspace) {
    let home = TempWorkspace::new(&format!("{tag}_home"));
    let database = home.child("state.db");
    rusqlite::Connection::open(&database)
        .unwrap()
        .execute_batch(TREE_SCHEMA)
        .unwrap();
    spend(&database, 100, 5.0);
    let entry = ProviderEntry {
        env: BTreeMap::from([(
            HERMES_HOME_ENV.to_string(),
            home.child("").to_string_lossy().into_owned(),
        )]),
        ..ProviderEntry::default()
    };
    let mut spec = spec_with(None);
    spec.resume_session_id = Some(SESSION_ID.to_string());
    let acp = start_entry(tag, groups, spec, &entry, (STARTUP, STARTUP));
    (acp, database, home)
}

fn spent_by_the_turn(events: &[AgentEvent]) -> (u64, f64) {
    match events.last() {
        Some(AgentEvent::TurnEnded {
            usage: Some(usage),
            cost_usd: Some(cost),
            ..
        }) => (usage.input, *cost),
        other => panic!("a priced turn, got {other:?}"),
    }
}

#[test]
fn a_resumed_session_bills_its_own_turns_and_sums_their_cost() {
    let (mut acp, database, _home) =
        resumed_with_history("hermes_acp_resume_cost", groups_of(RESUME));
    let events = acp.handle().take_events();
    until(&events, session_started);
    spend(&database, 150, 7.0);
    acp.handle().send_prompt(PROMPT).unwrap();
    let first = spent_by_the_turn(&until(&events, turn_ended));
    assert_eq!(first, (50, 2.0));
    spend(&database, 180, 9.0);
    acp.handle().send_prompt(PROMPT).unwrap();
    let second = spent_by_the_turn(&until(&events, turn_ended));
    assert_eq!(second, (30, 4.0));
}

#[test]
fn a_turn_cut_by_the_death_of_the_process_is_still_billed() {
    let (mut acp, database, _home) =
        resumed_with_history("hermes_acp_cut_cost", silent_prompt(groups_of(RESUME)));
    let events = acp.handle().take_events();
    until(&events, session_started);
    acp.handle().send_prompt(PROMPT).unwrap();
    reply_wait(&acp, |acp| {
        acp.methods().contains(&METHOD_PROMPT.to_string())
    });
    spend(&database, 150, 7.0);
    let pipes = acp.runner.pipes.lock().unwrap().clone().unwrap();
    pipes.killed.store(true, Ordering::SeqCst);
    let seen = until(&events, turn_ended);
    assert_eq!(spent_by_the_turn(&seen), (50, 2.0));
}

/// A session whose handshake never gets its first answer.
fn silent_handshake(tag: &str) -> Acp {
    let groups = vec![Group {
        method: "initialize".to_string(),
        frames: Vec::new(),
    }];
    let acp = start(tag, groups, spec_with(None), &[]);
    reply_wait(&acp, |acp| !acp.sent().is_empty());
    acp
}

#[test]
fn a_process_dying_during_the_handshake_reports_the_error_before_the_exit() {
    let mut acp = silent_handshake("hermes_acp_dead_handshake");
    let pipes = acp.runner.pipes.lock().unwrap().clone().unwrap();
    pipes.killed.store(true, Ordering::SeqCst);
    handshake_failure(&mut acp);
}

#[test]
fn an_interrupt_during_the_handshake_ends_the_waiting_turn() {
    let mut acp = silent_handshake("hermes_acp_early_interrupt");
    let events = acp.handle().take_events();
    acp.handle().send_prompt(PROMPT).unwrap();
    acp.handle().interrupt().unwrap();
    let seen = until(&events, turn_ended);
    assert!(matches!(
        seen.last(),
        Some(AgentEvent::TurnEnded {
            is_error: false,
            ..
        })
    ));
}

#[test]
fn a_server_with_no_command_is_refused() {
    let configuration = McpConfiguration {
        servers: vec![McpServerConfig {
            name: "local".to_string(),
            transport: McpTransport::Stdio,
            url: None,
            headers: BTreeMap::new(),
            command: None,
            args: Vec::new(),
            env: BTreeMap::new(),
        }],
        environment: BTreeMap::new(),
    };
    let error = super::acp_servers(&configuration, &BTreeMap::new())
        .err()
        .expect("refused");
    assert_eq!(
        error.to_string(),
        "invalid providers config: MCP server `local` has no command"
    );
}
