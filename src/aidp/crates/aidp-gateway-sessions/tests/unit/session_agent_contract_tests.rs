use super::*;
use aidp_agents::models::agent_handle::AgentHandle;
use aidp_agents::{AgentControl, Capabilities, ExitReason};
use aidp_core::process_runner::ScriptedProcessRunner;
use aidp_gateway_base::models::constants::launch_policy::IMAGES_UNSUPPORTED;
use aidp_gateway_base::models::constants::session_elements::IMAGES_ONLY_PROMPT;
use aidp_gateway_base::models::launch::Launch;
use aidp_gateway_base::models::origin::Origin;
use aidp_gateway_base::models::pending_question::PendingQuestion;
use aidp_gateway_base::models::start_request::StartRequest;
use aidp_testkit::wait::wait_until;
use aidp_testkit::{env_guard::EnvGuard, temp_workspace::TempWorkspace};
use std::sync::mpsc::{Receiver, Sender};

const VAULT: &str = "AIDP_VAULT";
const OFF: &str = "off";
const PROVIDER_ID: &str = "claude";
const PROMPT: &str = "hello";
const WAIT: Duration = Duration::from_secs(5);
const PROMPT_FAILURE: &str = "boom";
const EXPECTED_PROMPT_FAILURE: &str = "Failed to send initial prompt: boom";
const UNKNOWN_PROVIDER: &str = "no-such-provider";
const UNKNOWN_PROJECT: &str = "no-such-project";
const PROMPT_REQUIRED: &str = "prompt is required";
const BAD_DENY_RULE: &str = "git push:*";
const REQUEST_ID: &str = "control-1";
const TOOL_USE_ID: &str = "tool-use-1";
const FILE_NAME: &str = "notes.txt";
const FILE_BASE64: &str = "aGVsbG8=";
const FILE_TEXT: &str = "hello";
const BAD_BASE64: &str = "%%%";
const IMAGE_KIND: &str = "image";

#[derive(Default)]
struct Calls {
    busy: bool,
    prompts: Vec<String>,
    images: usize,
    cancels: usize,
    closes: usize,
    interrupts: usize,
    status_at_first_cancel: Option<SessionStatus>,
}

type ManagerSlot = Arc<Mutex<Option<Arc<SessionManager>>>>;

struct ContractControl {
    calls: Arc<Mutex<Calls>>,
    events: Sender<AgentEvent>,
    close_supported: bool,
    prompt_fails: bool,
    prompt_gate: Option<(Sender<()>, Mutex<Receiver<()>>)>,
    manager: ManagerSlot,
}

impl AgentControl for ContractControl {
    fn cancel(&self) -> Result<(), AgentError> {
        let status = lock(&self.manager).as_ref().and_then(|manager| {
            manager
                .list(None, None, 1)
                .first()
                .map(|record| record.status)
        });
        let mut calls = lock(&self.calls);
        calls.cancels += 1;
        calls.status_at_first_cancel.get_or_insert(status.unwrap());
        drop(calls);
        if let Some((release, _)) = &self.prompt_gate {
            let _ = release.send(());
        }
        let _ = self.events.send(AgentEvent::Exited {
            code: None,
            reason: ExitReason::Cancelled,
        });
        Ok(())
    }
    fn reply_permission(&self, _: &str, _: bool) -> Result<(), AgentError> {
        Err(AgentError::UnsupportedControl)
    }
    fn wait(&self) -> Result<ExitReason, AgentError> {
        Ok(ExitReason::Cancelled)
    }
    fn send_message(
        &self,
        text: &str,
        images: &[aidp_agents::AgentImage],
    ) -> Result<(), AgentError> {
        if self.prompt_fails {
            return Err(AgentError::Io(std::io::Error::other(PROMPT_FAILURE)));
        }
        if lock(&self.calls).busy {
            return Err(AgentError::Busy(PROMPT_FAILURE.to_string()));
        }
        lock(&self.calls).prompts.push(text.to_string());
        lock(&self.calls).images += images.len();
        if let Some((_, released)) = &self.prompt_gate {
            let _ = lock(released).recv();
            return Err(AgentError::Io(std::io::ErrorKind::BrokenPipe.into()));
        }
        Ok(())
    }
    fn interrupt(&self) -> Result<(), AgentError> {
        lock(&self.calls).interrupts += 1;
        Ok(())
    }
    fn close_input(&self) -> Result<(), AgentError> {
        lock(&self.calls).closes += 1;
        if self.close_supported {
            return Ok(());
        }
        Err(AgentError::UnsupportedControl)
    }
}

struct ContractProvider {
    calls: Arc<Mutex<Calls>>,
    events: Arc<Mutex<Option<Sender<AgentEvent>>>>,
    close_supported: bool,
    prompt_fails: bool,
    prompt_blocks: bool,
    manager: ManagerSlot,
}

impl AgentProvider for ContractProvider {
    fn id(&self) -> &str {
        PROVIDER_ID
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            images: self.close_supported,
            ..Capabilities::default()
        }
    }
    fn start(&self, _spec: AgentSpec) -> Result<AgentHandle, AgentError> {
        let (sender, receiver) = std::sync::mpsc::channel();
        *lock(&self.events) = Some(sender.clone());
        let (release, released) = std::sync::mpsc::channel();
        let control = ContractControl {
            calls: self.calls.clone(),
            events: sender,
            close_supported: self.close_supported,
            prompt_fails: self.prompt_fails,
            prompt_gate: self.prompt_blocks.then(|| (release, Mutex::new(released))),
            manager: self.manager.clone(),
        };
        Ok(AgentHandle::new(receiver, Box::new(control)))
    }
}

struct Rig {
    manager: Arc<SessionManager>,
    project_id: String,
    calls: Arc<Mutex<Calls>>,
    events: Arc<Mutex<Option<Sender<AgentEvent>>>>,
    _workspace: TempWorkspace,
    _environment: EnvGuard,
}

impl Rig {
    fn new(tag: &str, close_supported: bool, prompt_fails: bool) -> Self {
        Self::with_prompt_blocking(tag, close_supported, prompt_fails, false)
    }

    fn with_prompt_blocking(
        tag: &str,
        close_supported: bool,
        prompt_fails: bool,
        prompt_blocks: bool,
    ) -> Self {
        let environment = EnvGuard::set(VAULT, OFF);
        let workspace = TempWorkspace::new(tag);
        let state = workspace.child("state");
        std::fs::create_dir_all(&state).unwrap();
        let project_dir = workspace.child("project");
        std::fs::create_dir_all(&project_dir).unwrap();
        let projects = Arc::new(Projects::load(&state));
        let project = projects.add(project_dir.to_str().unwrap());
        let calls = Arc::new(Mutex::new(Calls::default()));
        let events = Arc::new(Mutex::new(None));
        let slot = ManagerSlot::default();
        let provider = ContractProvider {
            calls: calls.clone(),
            events: events.clone(),
            close_supported,
            prompt_fails,
            prompt_blocks,
            manager: slot.clone(),
        };
        let manager = SessionManager::load_with_runner(
            &state,
            Arc::new(Bus::new()),
            projects,
            Arc::new(ScriptedProcessRunner::new()),
        )
        .with_provider(PROVIDER_ID, Arc::new(provider));
        *lock(&slot) = Some(manager.clone());
        Self {
            manager,
            project_id: project.id,
            calls,
            events,
            _workspace: workspace,
            _environment: environment,
        }
    }

    fn request(&self) -> StartRequest {
        StartRequest {
            project_id: self.project_id.clone(),
            engine: Some(ENGINE_PROMPT.to_string()),
            prompt: Some(PROMPT.to_string()),
            ..StartRequest::default()
        }
    }

    fn launch(&self, request: StartRequest) -> String {
        match self.manager.start(request).unwrap() {
            Launch::Started(record) => record.id,
            Launch::Queued(_) => panic!("expected an immediate launch"),
        }
    }

    fn emit(&self, event: AgentEvent) {
        lock(&self.events)
            .as_ref()
            .expect("the agent is started")
            .send(event)
            .unwrap();
    }

    fn wait_for(&self, what: &str, condition: impl Fn(&Self) -> bool) {
        wait_until(what, WAIT, || condition(self));
    }
}

fn turn_ended() -> AgentEvent {
    AgentEvent::TurnEnded {
        is_error: false,
        subtype: None,
        result: String::new(),
        cost_usd: None,
        usage: None,
        duration_ms: None,
    }
}

/// The gateway sends the first prompt itself, through the control, once the session is live.
#[test]
fn the_initial_prompt_is_sent_through_the_control_after_the_launch() {
    let rig = Rig::new("contract_prompt", true, false);
    let id = rig.launch(rig.request());
    let record = rig.manager.get(&id).unwrap();
    assert_eq!(lock(&rig.calls).prompts, vec![record.prompt]);
    assert!(rig.manager.is_running(&id));
}

fn has_event(rig: &Rig, id: &str, kind: &str, field: &str, value: &str) -> bool {
    rig.manager
        .events(id)
        .iter()
        .any(|event| event["kind"] == kind && event[field] == value)
}

/// Messages an agent refuses during its turn show at once and go out together when the turn ends.
#[test]
fn messages_refused_during_a_turn_are_sent_when_it_ends() {
    let rig = Rig::new("contract_held", true, false);
    let id = rig.launch(rig.request());
    lock(&rig.calls).busy = true;
    for text in ["one", "two"] {
        rig.manager.reply(&id, &json!({ "text": text })).unwrap();
        assert!(has_event(&rig, &id, "user_message", "text", text));
    }
    assert_eq!(lock(&rig.calls).prompts.len(), 1);
    lock(&rig.calls).busy = false;
    rig.emit(turn_ended());
    rig.wait_for("the held messages", |rig| {
        lock(&rig.calls).prompts.last().map(String::as_str) == Some("one\n\ntwo")
    });
    assert_eq!(lock(&rig.calls).closes, 0);
    rig.emit(turn_ended());
    rig.wait_for("the close after the last turn", |rig| {
        lock(&rig.calls).closes == 1
    });
    assert_eq!(lock(&rig.calls).prompts.len(), 2);
}

/// A session that ends with a held message says that it was not sent.
#[test]
fn a_held_message_is_reported_when_the_session_ends_first() {
    let rig = Rig::new("contract_held_lost", true, false);
    let id = rig.launch(rig.request());
    lock(&rig.calls).busy = true;
    rig.manager.reply(&id, &json!({ "text": "one" })).unwrap();
    rig.emit(AgentEvent::Exited {
        code: Some(1),
        reason: ExitReason::Failed,
    });
    rig.wait_for("the end", |rig| !rig.manager.is_running(&id));
    assert!(has_event(&rig, &id, "error", "message", HELD_MESSAGE_LOST));
}

fn launch_file(data_base64: &str) -> aidp_gateway_base::models::launch_file::LaunchFile {
    aidp_gateway_base::models::launch_file::LaunchFile {
        filename: FILE_NAME.to_string(),
        data_base64: data_base64.to_string(),
    }
}

/// The first message carries its images, and its files as saved uploads named in the prompt.
#[test]
fn a_launch_sends_its_images_and_saves_its_files() {
    let rig = Rig::new("contract_launch_files", true, false);
    let id = rig.launch(StartRequest {
        attachments: vec![aidp_gateway_base::models::attachment::Attachment {
            media_type: aidp_gateway_base::models::enums::image_media_type::ImageMediaType::Png,
            data_base64: FILE_BASE64.to_string(),
        }],
        files: vec![launch_file(FILE_BASE64), launch_file(FILE_BASE64)],
        ..rig.request()
    });
    let saved = rig.manager.uploads_dir(&id).join(FILE_NAME);
    assert_eq!(std::fs::read_to_string(&saved).unwrap(), FILE_TEXT);
    let calls = lock(&rig.calls);
    assert_eq!(calls.images, 1);
    assert!(calls.prompts[0].starts_with(PROMPT));
    assert!(calls.prompts[0].contains(&saved.display().to_string()));
    drop(calls);
    assert_eq!(
        std::fs::read_dir(saved.parent().unwrap()).unwrap().count(),
        2
    );
    let events = rig.manager.events(&id);
    assert!(
        events.iter().any(|event| event["kind"] == IMAGE_KIND),
        "{events:?}"
    );
    rig.manager.cancel(&id).unwrap();
    rig.wait_for("the deletion", |rig| rig.manager.delete(&id).unwrap());
    assert!(!saved.exists());
}

/// A message of images only still has a prompt; a provider without images refuses it at once.
#[test]
fn a_launch_with_only_images_has_a_prompt_and_needs_the_capability() {
    let attachments = || {
        vec![aidp_gateway_base::models::attachment::Attachment {
            media_type: aidp_gateway_base::models::enums::image_media_type::ImageMediaType::Png,
            data_base64: FILE_BASE64.to_string(),
        }]
    };
    let rig = Rig::new("contract_launch_image_only", true, false);
    let id = rig.launch(StartRequest {
        prompt: None,
        attachments: attachments(),
        ..rig.request()
    });
    assert_eq!(rig.manager.get(&id).unwrap().prompt, IMAGES_ONLY_PROMPT);
    let text_only = Rig::new("contract_launch_text_only", false, false);
    let refused = text_only.manager.start(StartRequest {
        attachments: attachments(),
        ..text_only.request()
    });
    assert_eq!(refused.err().unwrap().to_string(), IMAGES_UNSUPPORTED);
}

/// A refused launch leaves no uploaded file behind.
#[test]
fn a_refused_launch_removes_its_uploads() {
    let rig = Rig::new("contract_launch_files_refused", true, false);
    let refused = rig.manager.start(StartRequest {
        files: vec![launch_file(FILE_BASE64), launch_file(BAD_BASE64)],
        ..rig.request()
    });
    assert!(refused.is_err());
    let left = std::fs::read_dir(&rig.manager.dir)
        .map(|entries| {
            entries
                .flatten()
                .filter(|entry| entry.path().join(FILE_NAME).exists())
                .count()
        })
        .unwrap_or_default();
    assert_eq!(left, 0);
}

/// A refused first prompt is stored as the error event the session always used.
#[test]
fn a_failed_initial_prompt_is_stored_as_an_error_event() {
    let rig = Rig::new("contract_prompt_failure", true, true);
    let id = rig.launch(rig.request());
    let events = rig.manager.events(&id);
    assert!(
        events
            .iter()
            .any(|event| event["kind"] == "error" && event["message"] == EXPECTED_PROMPT_FAILURE),
        "{events:?}"
    );
}

/// A refused reply is stored as an error event carrying `message`, not `text`.
#[test]
fn a_failed_reply_is_stored_as_an_error_event_with_message() {
    let rig = Rig::new("contract_reply_failure", true, true);
    let id = rig.launch(rig.request());
    assert!(rig.manager.reply(&id, &json!({ "text": PROMPT })).is_err());
    let events = rig.manager.events(&id);
    let error = events
        .iter()
        .find(|event| event["kind"] == "error" && event["message"] != EXPECTED_PROMPT_FAILURE)
        .expect("reply error event");
    assert!(
        error["message"]
            .as_str()
            .is_some_and(|message| message.contains(PROMPT_FAILURE)),
        "{error:?}"
    );
    assert!(error.get("text").is_none(), "{error:?}");
}

/// A provider that cannot close its input is cancelled when an auto-close session ends its turn.
#[test]
fn an_unsupported_close_input_cancels_an_auto_close_session() {
    let rig = Rig::new("contract_auto_close", false, false);
    let id = rig.launch(StartRequest {
        auto_close: Some(true),
        ..rig.request()
    });
    rig.emit(turn_ended());
    rig.wait_for("the cancel", |rig| lock(&rig.calls).cancels > 0);
    assert_eq!(lock(&rig.calls).closes, 1);
    rig.wait_for("the end of the session", |rig| !rig.manager.is_running(&id));
}

/// A provider that can close its input is left running after the turn.
#[test]
fn a_supported_close_input_does_not_cancel_an_auto_close_session() {
    let rig = Rig::new("contract_auto_close_ok", true, false);
    rig.launch(StartRequest {
        auto_close: Some(true),
        ..rig.request()
    });
    rig.emit(turn_ended());
    rig.wait_for("the close", |rig| lock(&rig.calls).closes > 0);
    assert_eq!(lock(&rig.calls).cancels, 0);
}

/// Cancelling closes the input first, and kills the agent when it cannot be closed.
#[test]
fn cancel_closes_the_input_then_falls_back_to_killing_the_agent() {
    let rig = Rig::new("contract_cancel", false, false);
    let id = rig.launch(rig.request());
    rig.manager.cancel(&id).unwrap();
    assert!(lock(&rig.calls).closes >= 1);
    assert!(lock(&rig.calls).cancels >= 1);
}

/// The session is marked cancelling before the agent is told to stop, so its exit ends it cancelled.
#[test]
fn cancel_marks_the_session_before_it_stops_the_agent() {
    let rig = Rig::new("contract_cancel_order", false, false);
    let id = rig.launch(rig.request());
    rig.manager.cancel(&id).unwrap();
    assert_eq!(
        lock(&rig.calls).status_at_first_cancel,
        Some(SessionStatus::Cancelling)
    );
}

/// A prompt write that never returns must not stop a cancel from killing the agent.
#[test]
fn cancel_is_not_blocked_by_a_stuck_initial_prompt_write() {
    let rig = Rig::with_prompt_blocking("contract_cancel_stuck", false, false, true);
    let request = rig.request();
    let manager = rig.manager.clone();
    let launcher = std::thread::spawn(move || manager.start(request).map(|_| ()));
    rig.wait_for("the prompt write", |rig| {
        !lock(&rig.calls).prompts.is_empty()
    });
    let id = rig.manager.list(None, None, 1)[0].id.clone();
    rig.manager.cancel(&id).unwrap();
    launcher.join().unwrap().unwrap();
    rig.wait_for("the end of the session", |rig| !rig.manager.is_running(&id));
    assert_eq!(
        rig.manager.get(&id).unwrap().status,
        SessionStatus::Cancelled
    );
}

/// An unknown project is reported before an unknown provider.
#[test]
fn an_unknown_project_wins_over_an_unknown_provider() {
    let rig = Rig::new("contract_order_project", true, false);
    let error = rig
        .manager
        .start(StartRequest {
            project_id: UNKNOWN_PROJECT.to_string(),
            provider: Some(UNKNOWN_PROVIDER.to_string()),
            ..rig.request()
        })
        .err()
        .expect("the launch is refused");
    assert!(matches!(
        error.downcast_ref::<aidp_core::domain_error::DomainError>(),
        Some(aidp_core::domain_error::DomainError::NotFound(_))
    ));
}

/// A missing prompt is reported before a bad tier, effort or permission mode.
#[test]
fn a_missing_prompt_wins_over_a_bad_option() {
    let rig = Rig::new("contract_order_prompt", true, false);
    for request in [
        StartRequest {
            model: Some("bad model".to_string()),
            ..StartRequest::default()
        },
        StartRequest {
            effort: Some("loud".to_string()),
            ..StartRequest::default()
        },
        StartRequest {
            permission_mode: Some("bogus".to_string()),
            provider: Some(UNKNOWN_PROVIDER.to_string()),
            ..StartRequest::default()
        },
    ] {
        let error = rig
            .manager
            .start(StartRequest {
                project_id: rig.project_id.clone(),
                engine: Some(ENGINE_PROMPT.to_string()),
                ..request
            })
            .err()
            .expect("the launch is refused");
        assert_eq!(error.to_string(), PROMPT_REQUIRED);
    }
}

/// A deny rule with permission syntax is refused first, whatever the provider implements.
#[test]
fn a_bad_deny_rule_is_refused_before_the_provider_is_resolved() {
    let rig = Rig::new("contract_order_deny", true, false);
    let error = rig
        .manager
        .start(StartRequest {
            limits: aidp_gateway_base::models::mcp_launch_limits::McpLaunchLimits {
                denied_shell_commands: vec![BAD_DENY_RULE.to_string()],
                ..Default::default()
            },
            provider: Some(UNKNOWN_PROVIDER.to_string()),
            ..rig.request()
        })
        .err()
        .expect("the launch is refused");
    assert_eq!(
        error.to_string(),
        AgentError::InvalidReply(
            aidp_agents::models::constants::launch_policy::INVALID_DENY_RULE.to_string()
        )
        .to_string()
    );
}

/// An unknown provider named by the request is reported as a launch override.
#[test]
fn an_unknown_provider_is_refused_at_launch() {
    let rig = Rig::new("contract_unknown_provider", true, false);
    let error = rig
        .manager
        .start(StartRequest {
            provider: Some(UNKNOWN_PROVIDER.to_string()),
            ..rig.request()
        })
        .err()
        .expect("the launch is refused");
    assert!(matches!(
        error.downcast_ref::<AgentError>(),
        Some(AgentError::UnknownProvider { .. })
    ));
}

fn question_record_rig(tag: &str) -> (Rig, String, Arc<Live>) {
    let rig = Rig::new(tag, true, false);
    let id = rig.launch(rig.request());
    let live = rig.manager.live_of(&id).unwrap();
    (rig, id, live)
}

fn questions() -> Value {
    json!([{ "question": "A?" }])
}

/// A question refused when asked is asked again when its request arrives.
#[test]
fn a_refused_question_is_asked_again_by_its_request() {
    let (rig, id, live) = question_record_rig("contract_refused_question");
    rig.manager
        .update(&id, |record| record.status = SessionStatus::Cancelling);
    let asked = rig.manager.ask_question(
        &id,
        PendingQuestion {
            tool_use_id: TOOL_USE_ID.to_string(),
            questions: questions(),
            permission_request_id: None,
            control_request_id: None,
        },
    );
    assert!(!asked);
    rig.manager
        .update(&id, |record| record.status = SessionStatus::Running);
    rig.manager
        .queue_question_request(&id, &live, REQUEST_ID.to_string(), questions());
    let pending = rig.manager.get(&id).unwrap().pending_question.unwrap();
    assert_eq!(pending.tool_use_id, REQUEST_ID);
    assert_eq!(pending.control_request_id.as_deref(), Some(REQUEST_ID));
}

/// A request that follows an asked question attaches to it instead of asking again.
#[test]
fn a_request_attaches_to_the_pending_question() {
    let (rig, id, live) = question_record_rig("contract_attached_question");
    assert!(rig.manager.ask_question(
        &id,
        PendingQuestion {
            tool_use_id: TOOL_USE_ID.to_string(),
            questions: questions(),
            permission_request_id: None,
            control_request_id: None,
        },
    ));
    rig.manager
        .queue_question_request(&id, &live, REQUEST_ID.to_string(), questions());
    let pending = rig.manager.get(&id).unwrap().pending_question.unwrap();
    assert_eq!(pending.tool_use_id, TOOL_USE_ID);
    assert_eq!(pending.control_request_id.as_deref(), Some(REQUEST_ID));
    assert_eq!(
        rig.manager
            .events(&id)
            .iter()
            .filter(|event| event["kind"] == "question")
            .count(),
        0
    );
}

/// Two questions with the same or an empty text are answered by position.
#[test]
fn answers_follow_the_position_of_the_question() {
    let questions = json!([{ "question": "" }, { "question": "" }, { "question": "Same?" }, { "question": "Same?" }]);
    let replies = json!({
        "0": { "answer": "first" },
        "1": { "answer": ["second", "again"], "note": "n" },
        "Same?": { "answer": "text" },
    });
    let answers = agent_answers(&questions, &replies);
    let by_index: Vec<(usize, Vec<String>)> = answers
        .iter()
        .map(|answer| (answer.index, answer.labels.clone()))
        .collect();
    assert_eq!(
        by_index,
        vec![
            (0, vec!["first".to_string()]),
            (1, vec!["second".to_string(), "again".to_string()]),
            (2, vec!["text".to_string()]),
            (3, vec!["text".to_string()]),
        ]
    );
}

/// A built-in id nobody registered is refused with the origin that named it.
#[test]
fn an_unregistered_builtin_provider_reports_where_it_was_named() {
    let rig = Rig::new("contract_unregistered", true, false);
    let error = rig
        .manager
        .start(StartRequest {
            provider: Some(aidp_agents::config::FAKE_PROVIDER.to_string()),
            ..rig.request()
        })
        .err()
        .expect("the launch is refused");
    assert!(matches!(
        error.downcast_ref::<AgentError>(),
        Some(AgentError::UnknownProvider {
            origin: aidp_agents::ProviderOrigin::LaunchOverride,
            ..
        })
    ));
}

struct ChainedQuestionControl {
    on_answer: Box<dyn Fn() -> Result<(), AgentError> + Send + Sync>,
}

impl AgentControl for ChainedQuestionControl {
    fn cancel(&self) -> Result<(), AgentError> {
        Ok(())
    }
    fn answer_question(
        &self,
        _id: &str,
        _answers: &[aidp_agents::AgentAnswer],
    ) -> Result<(), AgentError> {
        (self.on_answer)()
    }
    fn reply_permission(&self, _id: &str, _allow: bool) -> Result<(), AgentError> {
        Ok(())
    }
    fn wait(&self) -> Result<ExitReason, AgentError> {
        Ok(ExitReason::Completed)
    }
    fn send_message(
        &self,
        _text: &str,
        _images: &[aidp_agents::AgentImage],
    ) -> Result<(), AgentError> {
        Ok(())
    }
    fn interrupt(&self) -> Result<(), AgentError> {
        Ok(())
    }
    fn close_input(&self) -> Result<(), AgentError> {
        Ok(())
    }
}

#[test]
fn next_question_during_reply_is_preserved_not_clobbered() {
    let (rig, id, live) = question_record_rig("contract_next_question_race");
    let next_id = "req-next";
    let next_questions = json!([{ "question": "Next?" }]);
    let manager = rig.manager.clone();
    let session_id = id.clone();
    let live_clone = live.clone();
    let questions_clone = next_questions.clone();
    *lock(&live.handle) = Some(Arc::new(ChainedQuestionControl {
        on_answer: Box::new(move || {
            manager.queue_question_request(
                &session_id,
                &live_clone,
                next_id.to_string(),
                questions_clone.clone(),
            );
            Ok(())
        }),
    }));
    assert!(rig.manager.ask_question(
        &id,
        PendingQuestion {
            tool_use_id: "req-1".to_string(),
            questions: questions(),
            permission_request_id: None,
            control_request_id: Some("req-1".to_string()),
        },
    ));
    rig.manager
        .reply(
            &id,
            &json!({
                crate::models::constants::question_reply::TOOL_USE_ID: "req-1",
                "answers": { "A?": { "answer": "Yes" } }
            }),
        )
        .unwrap();
    let pending = rig
        .manager
        .get(&id)
        .unwrap()
        .pending_question
        .expect("next question must stay pending");
    assert_eq!(pending.tool_use_id, next_id);
    assert_eq!(pending.control_request_id.as_deref(), Some(next_id));
    assert_eq!(pending.questions, next_questions);
}

#[test]
fn failed_answer_restores_pending_question_and_stale_id_is_refused() {
    let (rig, id, live) = question_record_rig("contract_restore_and_stale");
    *lock(&live.handle) = Some(Arc::new(ChainedQuestionControl {
        on_answer: Box::new(|| Err(AgentError::Config("boom".to_string()))),
    }));
    assert!(rig.manager.ask_question(
        &id,
        PendingQuestion {
            tool_use_id: "req-1".to_string(),
            questions: questions(),
            permission_request_id: None,
            control_request_id: Some("req-1".to_string()),
        },
    ));
    let stale = rig
        .manager
        .reply(
            &id,
            &json!({
                crate::models::constants::question_reply::TOOL_USE_ID: "req-old",
                "answers": { "A?": { "answer": "Yes" } }
            }),
        )
        .unwrap_err();
    assert!(stale
        .to_string()
        .contains(crate::models::constants::question_reply::STALE_QUESTION));
    assert_eq!(
        rig.manager
            .get(&id)
            .unwrap()
            .pending_question
            .unwrap()
            .tool_use_id,
        "req-1"
    );
    assert!(rig
        .manager
        .reply(
            &id,
            &json!({
                crate::models::constants::question_reply::TOOL_USE_ID: "req-1",
                "answers": { "A?": { "answer": "Yes" } }
            }),
        )
        .is_err());
    let restored = rig
        .manager
        .get(&id)
        .unwrap()
        .pending_question
        .expect("question must be restored on send failure");
    assert_eq!(restored.tool_use_id, "req-1");
}

type PermissionReplyHook = Box<dyn Fn(&str, bool) -> Result<(), AgentError> + Send + Sync>;

struct PermissionControl {
    on_reply: PermissionReplyHook,
}

impl AgentControl for PermissionControl {
    fn cancel(&self) -> Result<(), AgentError> {
        Ok(())
    }
    fn reply_permission(&self, id: &str, allow: bool) -> Result<(), AgentError> {
        (self.on_reply)(id, allow)
    }
    fn wait(&self) -> Result<ExitReason, AgentError> {
        Ok(ExitReason::Completed)
    }
    fn send_message(
        &self,
        _text: &str,
        _images: &[aidp_agents::AgentImage],
    ) -> Result<(), AgentError> {
        Ok(())
    }
    fn interrupt(&self) -> Result<(), AgentError> {
        Ok(())
    }
    fn close_input(&self) -> Result<(), AgentError> {
        Ok(())
    }
}

#[test]
fn permission_arriving_during_reply_never_replays_old_and_is_kept() {
    let (rig, id, live) = question_record_rig("contract_permission_race");
    let manager = rig.manager.clone();
    let session_id = id.clone();
    let live_clone = live.clone();
    *lock(&live.handle) = Some(Arc::new(PermissionControl {
        on_reply: Box::new(move |req_id, allow| {
            assert_eq!(req_id, "perm-1");
            assert!(allow);
            manager.queue_permission_request(
                &session_id,
                &live_clone,
                "perm-2".to_string(),
                "Write".to_string(),
                json!({ "file_path": "b.rs" }),
            );
            Ok(())
        }),
    }));
    rig.manager.queue_permission_request(
        &id,
        &live,
        "perm-1".to_string(),
        "Bash".to_string(),
        json!({ "command": "ls" }),
    );
    let wording = crate::models::hosted_permission_wording::HostedPermissionWording::new(
        rig.manager.provider_label(&id),
    );
    rig.manager
        .reply(
            &id,
            &json!({
                crate::models::constants::question_reply::TOOL_USE_ID: "perm-1",
                "answers": { wording.question(): { "answer": hosted_permission::ALLOW } }
            }),
        )
        .unwrap();
    let pending = rig
        .manager
        .get(&id)
        .unwrap()
        .pending_question
        .expect("second permission must stay pending");
    assert_eq!(pending.permission_request_id.as_deref(), Some("perm-2"));
    let shown_perm1 = rig
        .manager
        .events(&id)
        .iter()
        .filter(|event| event["kind"] == "question" && event["toolUseId"] == "perm-1")
        .count();
    assert_eq!(shown_perm1, 1);
}

#[test]
fn failed_permission_reply_keeps_request_and_restores_question() {
    let (rig, id, live) = question_record_rig("contract_permission_failure");
    *lock(&live.handle) = Some(Arc::new(PermissionControl {
        on_reply: Box::new(|_, _| Err(AgentError::Config("boom".to_string()))),
    }));
    rig.manager.queue_permission_request(
        &id,
        &live,
        "perm-1".to_string(),
        "Bash".to_string(),
        json!({ "command": "ls" }),
    );
    let wording = crate::models::hosted_permission_wording::HostedPermissionWording::new(
        rig.manager.provider_label(&id),
    );
    assert!(rig
        .manager
        .reply(
            &id,
            &json!({
                crate::models::constants::question_reply::TOOL_USE_ID: "perm-1",
                "answers": { wording.question(): { "answer": hosted_permission::ALLOW } }
            }),
        )
        .is_err());
    assert_eq!(
        lock(&live.permission_requests)
            .front()
            .map(|req| req.id.as_str()),
        Some("perm-1")
    );
    assert_eq!(
        rig.manager
            .get(&id)
            .unwrap()
            .pending_question
            .and_then(|question| question.permission_request_id)
            .as_deref(),
        Some("perm-1")
    );
}

/// A taken over run session stays open after its turns, takes messages, and ends once handed back.
#[test]
fn a_taken_over_session_stays_open_until_it_is_handed_back() {
    let rig = Rig::new("contract_take_over", true, false);
    let id = rig.launch(StartRequest {
        auto_close: Some(true),
        origin: Some(Origin::new(
            aidp_gateway_base::models::enums::origin_kind::OriginKind::Run.as_str(),
        )),
        ..rig.request()
    });
    let status = |rig: &Rig| rig.manager.get(&id).unwrap().status;
    assert!(rig.manager.take_over(&id).is_err(), "no agent session yet");
    assert!(rig.manager.hand_back(&id).is_err());
    rig.manager.update(&id, |record| {
        record.provider_session_id = Some("agent-session".to_string())
    });
    rig.manager.take_over(&id).unwrap();
    assert_eq!(lock(&rig.calls).interrupts, 1);
    assert!(rig.manager.take_over(&id).is_err());
    rig.emit(turn_ended());
    rig.wait_for("the idle session", |rig| status(rig) == SessionStatus::Idle);
    assert_eq!(lock(&rig.calls).closes, 0);
    rig.manager.reply(&id, &json!({ "text": "go" })).unwrap();
    assert_eq!(status(&rig), SessionStatus::Running);
    rig.manager.hand_back(&id).unwrap();
    assert_eq!(lock(&rig.calls).closes, 0, "the turn ends first");
    rig.emit(turn_ended());
    rig.wait_for("the close", |rig| lock(&rig.calls).closes == 1);
}

/// Handing back an idle session ends it at once; a chat of the user is never handed over.
#[test]
fn an_idle_session_ends_when_handed_back_and_a_chat_is_refused() {
    let rig = Rig::new("contract_hand_back", true, false);
    let id = rig.launch(StartRequest {
        auto_close: Some(false),
        origin: Some(Origin::new("studio-chat")),
        ..rig.request()
    });
    rig.emit(AgentEvent::TurnEnded {
        is_error: true,
        subtype: None,
        result: String::new(),
        cost_usd: None,
        usage: None,
        duration_ms: None,
    });
    rig.wait_for("the idle session", |rig| {
        rig.manager.get(&id).unwrap().status == SessionStatus::Idle
    });
    assert!(rig.manager.hand_back(&id).is_err());
    rig.manager.update(&id, |record| {
        record.origin =
            Origin::new(aidp_gateway_base::models::enums::origin_kind::OriginKind::Run.as_str())
    });
    rig.manager.hand_back(&id).unwrap();
    assert_eq!(lock(&rig.calls).closes, 1);
    rig.emit(AgentEvent::Exited {
        code: Some(0),
        reason: ExitReason::Completed,
    });
    rig.wait_for("the end", |rig| !rig.manager.is_running(&id));
    let status = rig.manager.get(&id).unwrap().status;
    assert_eq!(status, SessionStatus::Done, "the cut turn is no failure");
}
