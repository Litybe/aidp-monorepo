//! The exact lines a session writes to the child's stdin, and when it closes that pipe.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::bus::Bus;
use crate::projects::Projects;
use crate::sessions::{Launch, SessionManager, StartRequest};
use aidp_core::process_runner::{ProcessRunner, ProcessSpec, SpawnedChild};
use aidp_testkit::{EnvGuard, TempWorkspace};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

const UPDATE_ENV: &str = "UPDATE_GOLDEN";
const FIXTURE: &str = "tests/fixtures/claude_stdin/lines.json";
const PERMISSION_REQUEST: &str =
    include_str!("../../../aidp-provider-claude/tests/fixtures/claude_permissions/request.json");
const ASK_SINGLE: &str = include_str!("../fixtures/claude_ask_user_question/stream.jsonl");
const ASK_MULTI: &str = include_str!("../fixtures/claude_ask_user_question/multi.jsonl");
const STREAM: &str = include_str!("../fixtures/fake_provider/stream.jsonl");
const PERMISSION_QUESTION: &str = "Allow this Claude action?";
const SINGLE_QUESTION: &str = "Which colour, red or blue?";
const MULTI_COLOUR: &str = "Which colour: red or blue?";
const MULTI_FRUITS: &str = "Which fruits: apple, pear, plum?";
const IMAGE_DATA: &str = "iVBORw0KGgo=";
const REQUEST_ID_KEY: &str = "\"request_id\":\"";
const INTERRUPT_SUBTYPE: &str = "\"subtype\":\"interrupt\"";
const REQUEST_ID_PLACEHOLDER: &str = "<request-id>";
const WAIT: Duration = Duration::from_secs(5);
const POLL: Duration = Duration::from_millis(10);
const READ_POLL: Duration = Duration::from_millis(10);

struct PipeStdout {
    receiver: Receiver<Vec<u8>>,
    killed: Arc<AtomicBool>,
    pending: Vec<u8>,
}

impl Read for PipeStdout {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        loop {
            if !self.pending.is_empty() {
                let count = buffer.len().min(self.pending.len());
                buffer[..count].copy_from_slice(&self.pending[..count]);
                self.pending.drain(..count);
                return Ok(count);
            }
            match self.receiver.recv_timeout(READ_POLL) {
                Ok(bytes) => self.pending = bytes,
                Err(RecvTimeoutError::Timeout) if !self.killed.load(Ordering::SeqCst) => {}
                Err(_) => return Ok(0),
            }
        }
    }
}

struct PipeStdin {
    written: Arc<Mutex<Vec<u8>>>,
    closed: Arc<AtomicBool>,
}

impl Write for PipeStdin {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.written.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Drop for PipeStdin {
    fn drop(&mut self) {
        self.closed.store(true, Ordering::SeqCst);
    }
}

struct PipeChild {
    stdout: Option<PipeStdout>,
    stdin: Option<PipeStdin>,
    killed: Arc<AtomicBool>,
}

impl SpawnedChild for PipeChild {
    fn take_stdout(&mut self) -> Option<Box<dyn Read + Send>> {
        self.stdout
            .take()
            .map(|stdout| Box::new(stdout) as Box<dyn Read + Send>)
    }
    fn take_stdin(&mut self) -> Option<Box<dyn Write + Send>> {
        self.stdin
            .take()
            .map(|stdin| Box::new(stdin) as Box<dyn Write + Send>)
    }
    fn id(&self) -> Option<u32> {
        None
    }
    fn wait(&mut self) -> std::io::Result<i32> {
        Ok(0)
    }
    fn try_wait(&mut self) -> std::io::Result<Option<i32>> {
        Ok(self.killed.load(Ordering::SeqCst).then_some(0))
    }
    fn kill(&mut self) -> std::io::Result<()> {
        self.killed.store(true, Ordering::SeqCst);
        Ok(())
    }
}

#[derive(Clone)]
struct Pipes {
    feed: Sender<Vec<u8>>,
    written: Arc<Mutex<Vec<u8>>>,
    closed: Arc<AtomicBool>,
    killed: Arc<AtomicBool>,
}

#[derive(Default)]
struct PipeRunner {
    pipes: Mutex<Vec<Pipes>>,
}

impl ProcessRunner for PipeRunner {
    fn output(&self, _spec: &ProcessSpec) -> std::io::Result<std::process::Output> {
        Err(std::io::Error::other("output is not used by sessions"))
    }
    fn spawn(&self, _spec: &ProcessSpec) -> std::io::Result<Box<dyn SpawnedChild>> {
        let (feed, receiver) = mpsc::channel();
        let pipes = Pipes {
            feed,
            written: Arc::default(),
            closed: Arc::default(),
            killed: Arc::default(),
        };
        self.pipes.lock().unwrap().push(pipes.clone());
        Ok(Box::new(PipeChild {
            stdout: Some(PipeStdout {
                receiver,
                killed: pipes.killed.clone(),
                pending: Vec::new(),
            }),
            stdin: Some(PipeStdin {
                written: pipes.written,
                closed: pipes.closed,
            }),
            killed: pipes.killed,
        }))
    }
}

struct Running {
    manager: Arc<SessionManager>,
    id: String,
    pipes: Pipes,
    _workspace: TempWorkspace,
    _environment: EnvGuard,
}

impl Running {
    fn start(tag: &str, auto_close: bool) -> Self {
        let environment = EnvGuard::set("AIDP_VAULT", "off");
        let workspace = TempWorkspace::new(tag);
        let state_dir = workspace.child("state");
        std::fs::create_dir_all(&state_dir).unwrap();
        let project_dir = workspace.child("project");
        std::fs::create_dir_all(&project_dir).unwrap();
        let projects = Arc::new(Projects::load(&state_dir));
        let project = projects.add(project_dir.to_str().unwrap());
        let runner = Arc::new(PipeRunner::default());
        let manager = SessionManager::load_with_runner(
            &state_dir,
            Arc::new(Bus::new()),
            projects,
            runner.clone(),
        );
        let request = StartRequest {
            project_id: project.id,
            engine: Some("prompt".to_string()),
            prompt: Some("first prompt".to_string()),
            auto_close: Some(auto_close),
            ..StartRequest::default()
        };
        let Launch::Started(record) = manager.start(request).unwrap() else {
            panic!("expected an immediate launch");
        };
        let pipes = runner.pipes.lock().unwrap()[0].clone();
        let deadline = Instant::now() + WAIT;
        while pipes.written.lock().unwrap().is_empty() {
            assert!(
                Instant::now() < deadline,
                "the first prompt was never written"
            );
            std::thread::sleep(POLL);
        }
        Self {
            manager,
            id: record.id,
            pipes,
            _workspace: workspace,
            _environment: environment,
        }
    }

    fn feed(&self, lines: &str) {
        for line in lines.lines() {
            self.pipes
                .feed
                .send(format!("{line}\n").into_bytes())
                .unwrap();
        }
    }

    fn wait_for(&self, what: &str, condition: impl Fn(&Self) -> bool) {
        let deadline = Instant::now() + WAIT;
        while !condition(self) {
            assert!(Instant::now() < deadline, "timed out waiting for {what}");
            std::thread::sleep(POLL);
        }
    }

    fn wait_for_question(&self, hosted: bool) {
        self.wait_for("a pending question", |running| {
            running
                .manager
                .get(&running.id)
                .and_then(|record| record.pending_question)
                .is_some_and(|question| question.permission_request_id.is_some() == hosted)
        });
    }

    fn lines(&self) -> Vec<String> {
        String::from_utf8(self.pipes.written.lock().unwrap().clone())
            .unwrap()
            .lines()
            .map(mask_request_id)
            .collect()
    }

    fn snapshot(&self) -> Scenario {
        Scenario {
            lines: self.lines(),
            stdin_closed: self.pipes.closed.load(Ordering::SeqCst),
            child_killed: self.pipes.killed.load(Ordering::SeqCst),
        }
    }

    fn finish(self) -> Scenario {
        let scenario = self.snapshot();
        let _ = self.manager.cancel(&self.id);
        scenario
    }
}

fn mask_request_id(line: &str) -> String {
    let Some((head, tail)) = line.split_once(REQUEST_ID_KEY) else {
        return line.to_string();
    };
    if !line.contains(INTERRUPT_SUBTYPE) {
        return line.to_string();
    }
    let rest = tail.split_once('"').map_or("", |(_, rest)| rest);
    format!("{head}{REQUEST_ID_KEY}{REQUEST_ID_PLACEHOLDER}\"{rest}")
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Scenario {
    lines: Vec<String>,
    stdin_closed: bool,
    child_killed: bool,
}

fn answers(entries: Value) -> Value {
    json!({ "answers": entries })
}

fn asked(tag: &str, stream: &str, lines: usize, reply: Value) -> Scenario {
    let running = Running::start(tag, false);
    let prefix: Vec<&str> = stream.lines().take(lines).collect();
    running.feed(&prefix.join("\n"));
    running.wait_for("the question", |running| {
        running
            .manager
            .get(&running.id)
            .and_then(|record| record.pending_question)
            .is_some_and(|question| question.control_request_id.is_some() == (lines > 1))
    });
    running.manager.reply(&running.id, &reply).unwrap();
    running.finish()
}

fn permission(tag: &str, answer: &str) -> Scenario {
    let running = Running::start(tag, false);
    running.feed(PERMISSION_REQUEST);
    running.wait_for_question(true);
    running
        .manager
        .reply(
            &running.id,
            &answers(json!({ PERMISSION_QUESTION: { "answer": answer } })),
        )
        .unwrap();
    running.finish()
}

fn image_reply(text: Option<&str>) -> Value {
    let mut body =
        json!({ "attachments": [{ "mediaType": "image/png", "dataBase64": IMAGE_DATA }] });
    if let Some(text) = text {
        body["text"] = json!(text);
    }
    body
}

fn follow_up(tag: &str, bodies: &[Value]) -> Scenario {
    let running = Running::start(tag, false);
    for body in bodies {
        running.manager.reply(&running.id, body).unwrap();
    }
    running.finish()
}

fn turn_ended(tag: &str, auto_close: bool) -> Scenario {
    let running = Running::start(tag, auto_close);
    running.feed(STREAM);
    running.wait_for("the end of the turn", |running| {
        running
            .manager
            .get(&running.id)
            .is_some_and(|record| record.turns > 0)
    });
    if auto_close {
        running.wait_for("the closed pipe", |running| {
            running.pipes.closed.load(Ordering::SeqCst)
        });
        assert!(running
            .manager
            .reply(&running.id, &json!({ "text": "late" }))
            .is_err());
    }
    running.finish()
}

/// Everything the gateway writes on a Claude child's stdin, by scenario.
#[test]
fn it_claude_stdin_lines_are_stable() {
    let mut cases: BTreeMap<&str, Scenario> = BTreeMap::new();
    cases.insert("initial_prompt", follow_up("stdin_initial", &[]));
    cases.insert(
        "follow_up_text",
        follow_up("stdin_text", &[json!({ "text": "second prompt" })]),
    );
    cases.insert(
        "follow_up_text_and_image",
        follow_up("stdin_image", &[image_reply(Some("look at this"))]),
    );
    cases.insert(
        "follow_up_image_only",
        follow_up("stdin_image_only", &[image_reply(None)]),
    );
    cases.insert("permission_allow", permission("stdin_allow", "Allow"));
    cases.insert("permission_deny", permission("stdin_deny", "Deny"));
    cases.insert(
        "question_control_single",
        asked(
            "stdin_q_single",
            ASK_SINGLE,
            2,
            answers(json!({ SINGLE_QUESTION: { "answer": "Blue" } })),
        ),
    );
    cases.insert(
        "question_control_single_note",
        asked(
            "stdin_q_note",
            ASK_SINGLE,
            2,
            answers(json!({ SINGLE_QUESTION: { "answer": "Red", "note": "warmer" } })),
        ),
    );
    cases.insert(
        "question_control_multi",
        asked(
            "stdin_q_multi",
            ASK_MULTI,
            2,
            answers(json!({
                MULTI_COLOUR: { "answer": "Blue" },
                MULTI_FRUITS: { "answer": ["Apple", "Pear"], "note": "ripe" },
            })),
        ),
    );
    cases.insert(
        "question_fallback_single",
        asked(
            "stdin_f_single",
            ASK_SINGLE,
            1,
            answers(json!({ SINGLE_QUESTION: { "answer": "Blue", "note": "cooler" } })),
        ),
    );
    cases.insert(
        "question_fallback_multi",
        asked(
            "stdin_f_multi",
            ASK_MULTI,
            1,
            answers(json!({
                MULTI_COLOUR: { "answer": "Blue" },
                MULTI_FRUITS: { "answer": ["Apple", "Pear"] },
            })),
        ),
    );
    let interrupting = Running::start("stdin_interrupt", false);
    interrupting.manager.interrupt(&interrupting.id).unwrap();
    cases.insert("interrupt", interrupting.finish());
    cases.insert(
        "turn_end_without_auto_close",
        turn_ended("stdin_keep", false),
    );
    cases.insert("turn_end_with_auto_close", turn_ended("stdin_auto", true));
    let cancelled = Running::start("stdin_cancel", false);
    cancelled.manager.cancel(&cancelled.id).unwrap();
    cases.insert("cancel", cancelled.snapshot());
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(FIXTURE);
    if std::env::var(UPDATE_ENV).is_ok() {
        std::fs::write(&path, serde_json::to_string_pretty(&cases).unwrap() + "\n").unwrap();
    }
    let expected: BTreeMap<String, Scenario> =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let recorded: BTreeMap<String, Scenario> = cases
        .into_iter()
        .map(|(name, scenario)| (name.to_string(), scenario))
        .collect();
    assert_eq!(expected, recorded);
}
