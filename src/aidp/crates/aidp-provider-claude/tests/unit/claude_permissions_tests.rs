use super::*;
use crate::models::constants::{claude_permissions, claude_profile, launch_policy};
use aidp_agents::models::constants::launch_policy::{
    HEADLESS_DENIAL_GUIDANCE, HEADLESS_DENIED_COMMANDS,
};
use aidp_agents::PermissionMode;
use aidp_testkit::scripted_child::ScriptedChild;
use aidp_testkit::RecordingWriter;
use serde_json::json;

const REQUEST: &str = include_str!("../fixtures/claude_permissions/request.json");
const IMAGE_MEDIA_TYPE: &str = "image/png";
const IMAGE_DATA: &str = "AAAA";
const REQUEST_ID: &str = "permission-one";
const UNKNOWN_ID: &str = "unknown-permission";
const SHELL_PREFIX: &str = "git push";
const EXPECTED_SHELL_RULE: &str = "Bash(git push:*)";
const EXPECTED_RTK_RULE: &str = "Bash(rtk git push:*)";
const INVALID_PREFIX: &str = "git push)*";
const MODE: &str = "default";
const DONT_ASK_FLAG: &str = "dontAsk";
const BYPASS_FLAG: &str = "bypassPermissions";
const RESPONSE_FIELD: &str = "response";
const UPDATED_INPUT_FIELD: &str = "updatedInput";
const BEHAVIOR_FIELD: &str = "behavior";
const ALLOW_BEHAVIOR: &str = "allow";
const PERMISSION_MODE_FLAG: &str = "--permission-mode";

/// A launch spec in `mode`, headless or not, denying [`SHELL_PREFIX`] with ambient MCP disabled.
fn restricted_spec(mode: PermissionMode, headless: bool) -> AgentSpec {
    AgentSpec {
        permission_mode: mode,
        headless,
        strict_mcp_config: Some(true),
        denied_shell_commands: vec![SHELL_PREFIX.to_string()],
        ..Default::default()
    }
}

/// The value following `flag` in `args`.
fn flag_value<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
    let position = args.iter().position(|argument| argument == flag)?;
    args.get(position + 1).map(String::as_str)
}

/// A headless launch runs `dontAsk`, keeps its deny rules and strict MCP, relays no prompt.
#[test]
fn headless_sessions_run_dont_ask_without_a_prompt_relay() {
    let spec = restricted_spec(PermissionMode::HEADLESS_DEFAULT, true);
    let args = claude_session_args(&spec).unwrap();
    assert_eq!(flag_value(&args, PERMISSION_MODE_FLAG), Some(DONT_ASK_FLAG));
    assert!(
        !args.contains(&claude_permissions::PROMPT_TOOL_FLAG.to_string()),
        "{args:?}"
    );
    for expected in [
        EXPECTED_SHELL_RULE,
        EXPECTED_RTK_RULE,
        launch_policy::STRICT_MCP_FLAG,
    ] {
        assert!(args.contains(&expected.to_string()), "{args:?}");
    }
}

/// A headless launch also denies, plain and through rtk, the aidp verbs that publish, merge or deploy.
#[test]
fn headless_sessions_deny_the_aidp_publishing_verbs() {
    let spec = restricted_spec(PermissionMode::HEADLESS_DEFAULT, true);
    let args = claude_session_args(&spec).unwrap();
    for command in HEADLESS_DENIED_COMMANDS {
        for expected in [
            format!("Bash({command}:*)"),
            format!("Bash(rtk {command}:*)"),
        ] {
            assert!(args.contains(&expected), "{expected} missing from {args:?}");
        }
    }
}

/// A launch that may ask gets only the host's deny rules.
#[test]
fn asking_sessions_keep_only_the_host_deny_rules() {
    let spec = restricted_spec(PermissionMode::Default, false);
    let args = claude_session_args(&spec).unwrap();
    for command in HEADLESS_DENIED_COMMANDS {
        assert!(
            !args.contains(&format!("Bash({command}:*)")),
            "{command} denied in {args:?}"
        );
    }
}

/// A stage that may ask relays prompts over stdio in bypass and headless modes too (real claude
/// offers AskUserQuestion only then), keeping the mode and the deny rules.
#[test]
fn question_sessions_relay_prompts_in_every_mode() {
    for (mode, headless) in [
        (PermissionMode::Bypass, false),
        (PermissionMode::DontAsk, true),
    ] {
        let mut spec = restricted_spec(mode, headless);
        spec.ask_questions = true;
        let args = claude_session_args(&spec).unwrap();
        assert_eq!(
            flag_value(&args, PERMISSION_MODE_FLAG),
            Some(mode.legacy_wire_str())
        );
        assert_eq!(
            flag_value(&args, claude_permissions::PROMPT_TOOL_FLAG),
            Some(claude_permissions::STDIO)
        );
        assert!(args.contains(&EXPECTED_SHELL_RULE.to_string()), "{args:?}");
    }
}

/// A launch that may ask still relays its prompts over stdio, deny rules included.
#[test]
fn default_sessions_still_relay_prompts_over_stdio() {
    let spec = restricted_spec(PermissionMode::Default, false);
    let args = claude_session_args(&spec).unwrap();
    assert_eq!(flag_value(&args, PERMISSION_MODE_FLAG), Some(MODE));
    assert_eq!(
        flag_value(&args, claude_permissions::PROMPT_TOOL_FLAG),
        Some(claude_permissions::STDIO)
    );
    assert!(args.contains(&EXPECTED_SHELL_RULE.to_string()), "{args:?}");
}

#[test]
fn restrictions_preserve_existing_denies_and_disable_ambient_mcp() {
    let spec = AgentSpec {
        autonomous: true,
        strict_mcp_config: Some(true),
        mcp_servers: Some(Vec::new()),
        denied_shell_commands: vec![SHELL_PREFIX.to_string()],
        ..Default::default()
    };
    let args = restricted_claude_args(&spec).unwrap();
    assert_eq!(
        args.iter()
            .filter(|argument| *argument == claude_profile::DISALLOWED_TOOLS_FLAG)
            .count(),
        1
    );
    for expected in [
        claude_profile::ASK_USER_QUESTION_TOOL,
        EXPECTED_SHELL_RULE,
        EXPECTED_RTK_RULE,
        launch_policy::STRICT_MCP_FLAG,
    ] {
        assert!(args.contains(&expected.to_string()));
    }
}

/// A push launch with an allow list names every allow rule under one flag, each once.
#[test]
fn allow_rules_are_emitted_under_one_flag() {
    let spec = AgentSpec {
        autonomous: true,
        allowed_push_branch: Some("fix/pr-7".to_string()),
        allowed_tools: vec!["Read".to_string()],
        ..Default::default()
    };
    let args = restricted_claude_args(&spec).unwrap();
    let flag = args
        .iter()
        .position(|argument| argument == "--allowedTools")
        .unwrap();
    assert_eq!(
        args[flag..],
        [
            "--allowedTools",
            "Bash(git push)",
            "Bash(git push origin fix/pr-7)",
            "Bash(git push origin HEAD:fix/pr-7)",
            "Read",
        ]
    );
}

#[test]
fn permission_pattern_injection_is_rejected_before_launch() {
    let spec = AgentSpec {
        denied_shell_commands: vec![INVALID_PREFIX.to_string()],
        ..Default::default()
    };
    assert!(
        matches!(restricted_claude_args(&spec), Err(AgentError::InvalidReply(message)) if message == aidp_agents::models::constants::launch_policy::INVALID_DENY_RULE)
    );
}

#[test]
fn permission_control_preserves_original_tool_input_and_rejects_stale_ids() {
    let request: Value = serde_json::from_str(REQUEST).unwrap();
    let input = request["request"]["input"].clone();
    let writer = RecordingWriter::default();
    let permissions: PermissionCell = Arc::new(Mutex::new(BTreeMap::from([(
        REQUEST_ID.to_string(),
        input.clone(),
    )])));
    let control = ClaudeControl {
        child: Arc::new(Mutex::new(None)),
        stdin: Arc::new(Mutex::new(Some(Box::new(writer.clone())))),
        cancelled: Arc::new(AtomicBool::new(false)),
        exit: Arc::default(),
        permissions: permissions.clone(),
        questions: Arc::default(),
    };
    assert!(
        matches!(control.reply_permission(UNKNOWN_ID, true), Err(AgentError::InvalidReply(message)) if message == claude_permissions::INVALID_REQUEST)
    );
    assert!(writer.0.lock().unwrap().is_empty());
    control.reply_permission(REQUEST_ID, true).unwrap();
    assert!(
        matches!(control.reply_permission(REQUEST_ID, true), Err(AgentError::InvalidReply(message)) if message == claude_permissions::INVALID_REQUEST)
    );
    let bytes = writer.0.lock().unwrap();
    let response: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(response[RESPONSE_FIELD]["request_id"], REQUEST_ID);
    assert_eq!(
        response[RESPONSE_FIELD][RESPONSE_FIELD][BEHAVIOR_FIELD],
        ALLOW_BEHAVIOR
    );
    assert_eq!(
        response[RESPONSE_FIELD][RESPONSE_FIELD][UPDATED_INPUT_FIELD],
        input
    );
    assert!(permissions.lock().unwrap().is_empty());
}

fn persona_argument(args: &[String]) -> Option<&String> {
    let position = args
        .iter()
        .position(|argument| argument == "--append-system-prompt")?;
    args.get(position + 1)
}

#[test]
fn headless_sessions_get_the_denial_guidance_after_their_persona() {
    let mut spec = restricted_spec(PermissionMode::Default, true);
    let args = restricted_claude_args(&spec).unwrap();
    assert_eq!(
        persona_argument(&args).map(String::as_str),
        Some(HEADLESS_DENIAL_GUIDANCE)
    );
    spec.persona = Some("Be terse.".to_string());
    let args = restricted_claude_args(&spec).unwrap();
    let persona = persona_argument(&args).unwrap();
    assert!(persona.starts_with("Be terse."), "{persona}");
    assert!(persona.ends_with(HEADLESS_DENIAL_GUIDANCE));
}

#[test]
fn non_headless_sessions_get_no_denial_guidance() {
    let mut spec = restricted_spec(PermissionMode::Default, false);
    assert!(persona_argument(&restricted_claude_args(&spec).unwrap()).is_none());
    spec.persona = Some("Be terse.".to_string());
    let args = restricted_claude_args(&spec).unwrap();
    assert_eq!(
        persona_argument(&args).map(String::as_str),
        Some("Be terse.")
    );
}

#[test]
fn validate_session_id_rejects_metacharacters() {
    let provider = ClaudeCodeProvider::new(Arc::new(
        aidp_core::process_runner::ScriptedProcessRunner::new(),
    ));
    assert!(provider
        .validate_session_id("0b7c2e6a-1d2f-4c7e-9a2b-3c4d5e6f7a8b")
        .is_ok());
    assert!(provider.validate_session_id("x\" & calc").is_err());
    assert!(provider.validate_session_id("a.b_c").is_err());
}

#[test]
fn reply_content_is_bare_text_without_images_and_blocks_with_them() {
    assert_eq!(
        serde_json::to_value(reply_content("hi", &[])).unwrap(),
        json!("hi")
    );
    let blocks = [AgentImage {
        media_type: IMAGE_MEDIA_TYPE.to_string(),
        data_base64: IMAGE_DATA.to_string(),
    }];
    let content = serde_json::to_value(reply_content("look", &blocks)).unwrap();
    assert_eq!(content[0]["type"], "text");
    assert_eq!(content[1]["type"], "image");
    assert_eq!(content.as_array().map(Vec::len), Some(2));
}

struct OrderedChild {
    stdin: StdinCell,
    stdin_closed_at_kill: Arc<AtomicBool>,
}

impl SpawnedChild for OrderedChild {
    fn take_stdout(&mut self) -> Option<Box<dyn std::io::Read + Send>> {
        None
    }
    fn take_stdin(&mut self) -> Option<Box<dyn Write + Send>> {
        None
    }
    fn id(&self) -> Option<u32> {
        None
    }
    fn wait(&mut self) -> std::io::Result<i32> {
        Ok(0)
    }
    fn try_wait(&mut self) -> std::io::Result<Option<i32>> {
        Ok(None)
    }
    fn kill(&mut self) -> std::io::Result<()> {
        self.stdin_closed_at_kill
            .store(self.stdin.lock().unwrap().is_none(), Ordering::SeqCst);
        Ok(())
    }
}

fn control_over(writer: &RecordingWriter) -> ClaudeControl {
    ClaudeControl {
        child: Arc::new(Mutex::new(None)),
        stdin: Arc::new(Mutex::new(Some(Box::new(writer.clone())))),
        cancelled: Arc::new(AtomicBool::new(false)),
        exit: Arc::default(),
        permissions: Arc::default(),
        questions: Arc::default(),
    }
}

/// The first prompt is one user line, written even when it is empty.
#[test]
fn send_prompt_writes_one_user_line_even_when_empty() {
    for (prompt, expected) in [
        (
            "hi",
            "{\"type\":\"user\",\"message\":{\"role\":\"user\",\"content\":\"hi\"}}\n",
        ),
        (
            "",
            "{\"type\":\"user\",\"message\":{\"role\":\"user\",\"content\":\"\"}}\n",
        ),
    ] {
        let writer = RecordingWriter::default();
        control_over(&writer).send_prompt(prompt).unwrap();
        assert_eq!(
            String::from_utf8(writer.0.lock().unwrap().clone()).unwrap(),
            expected
        );
    }
}

struct WriterRunner(RecordingWriter);

impl aidp_core::process_runner::ProcessRunner for WriterRunner {
    fn output(&self, _spec: &ProcessSpec) -> std::io::Result<std::process::Output> {
        Err(std::io::Error::other("unused"))
    }
    fn spawn(&self, _spec: &ProcessSpec) -> std::io::Result<Box<dyn SpawnedChild>> {
        Ok(Box::new(ScriptedChild {
            stdin: self.0.clone(),
            ..ScriptedChild::default()
        }))
    }
}

/// A first prompt for an input that is already closed has nobody to reach and is not an error.
#[test]
fn send_prompt_on_a_closed_input_is_a_no_op() {
    let writer = RecordingWriter::default();
    let control = control_over(&writer);
    control.close_input().unwrap();
    control.send_prompt("hi").unwrap();
    assert!(writer.0.lock().unwrap().is_empty());
    assert!(control.send_message("hi", &[]).is_err());
}

/// Starting a session writes nothing: the first prompt is the caller's to send.
#[test]
fn start_writes_no_prompt() {
    let writer = RecordingWriter::default();
    let provider = ClaudeCodeProvider::new(Arc::new(WriterRunner(writer.clone())));
    let handle = provider.start(AgentSpec::default()).unwrap();
    handle.wait().unwrap();
    assert!(writer.0.lock().unwrap().is_empty());
}

/// Cancelling closes the child's input before it kills the child.
#[test]
fn cancel_closes_stdin_then_kills() {
    let writer = RecordingWriter::default();
    let control = control_over(&writer);
    let closed_at_kill = Arc::new(AtomicBool::new(false));
    *control.child.lock().unwrap() = Some(Box::new(OrderedChild {
        stdin: control.stdin.clone(),
        stdin_closed_at_kill: closed_at_kill.clone(),
    }));
    control.cancel().unwrap();
    assert!(closed_at_kill.load(Ordering::SeqCst));
    assert!(control.stdin.lock().unwrap().is_none());
}

struct TreeChild(Arc<AtomicBool>);

impl SpawnedChild for TreeChild {
    fn take_stdout(&mut self) -> Option<Box<dyn std::io::Read + Send>> {
        None
    }
    fn take_stdin(&mut self) -> Option<Box<dyn Write + Send>> {
        None
    }
    fn id(&self) -> Option<u32> {
        None
    }
    fn wait(&mut self) -> std::io::Result<i32> {
        Ok(0)
    }
    fn try_wait(&mut self) -> std::io::Result<Option<i32>> {
        Ok(None)
    }
    fn kill(&mut self) -> std::io::Result<()> {
        Ok(())
    }
    fn kill_tree(&mut self) -> std::io::Result<()> {
        self.0.store(true, Ordering::SeqCst);
        Ok(())
    }
}

/// Cancelling stops the whole tree: a `.cmd` shim would leave `node` behind.
#[test]
fn cancel_stops_the_process_tree() {
    let tree_killed = Arc::new(AtomicBool::new(false));
    let control = ClaudeControl {
        child: Arc::new(Mutex::new(Some(Box::new(TreeChild(tree_killed.clone()))))),
        stdin: Arc::default(),
        cancelled: Arc::new(AtomicBool::new(false)),
        exit: Arc::default(),
        permissions: Arc::default(),
        questions: Arc::default(),
    };
    control.cancel().unwrap();
    assert!(tree_killed.load(Ordering::SeqCst));
}

struct StuckWriter(std::sync::mpsc::Receiver<()>);

impl Write for StuckWriter {
    fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
        let _ = self.0.recv();
        Err(std::io::ErrorKind::BrokenPipe.into())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

struct ReleasingChild(std::sync::mpsc::Sender<()>);

impl SpawnedChild for ReleasingChild {
    fn take_stdout(&mut self) -> Option<Box<dyn std::io::Read + Send>> {
        None
    }
    fn take_stdin(&mut self) -> Option<Box<dyn Write + Send>> {
        None
    }
    fn id(&self) -> Option<u32> {
        None
    }
    fn wait(&mut self) -> std::io::Result<i32> {
        Ok(0)
    }
    fn try_wait(&mut self) -> std::io::Result<Option<i32>> {
        Ok(None)
    }
    fn kill(&mut self) -> std::io::Result<()> {
        let _ = self.0.send(());
        Ok(())
    }
}

/// A cancel kills the child even while a stdin write is stuck, which unblocks the write.
#[test]
fn cancel_kills_the_child_while_a_stdin_write_is_stuck() {
    let (release, released) = std::sync::mpsc::channel();
    let control = control_over(&RecordingWriter::default());
    *control.stdin.lock().unwrap() = Some(Box::new(StuckWriter(released)));
    *control.child.lock().unwrap() = Some(Box::new(ReleasingChild(release)));
    let writer = control.clone();
    let stuck = std::thread::spawn(move || writer.send_prompt("hello"));
    while control.stdin.try_lock().is_ok() {
        std::thread::yield_now();
    }
    control.cancel().unwrap();
    assert!(stuck.join().unwrap().is_err());
}

fn answer(index: usize, label: &str) -> AgentAnswer {
    AgentAnswer {
        index,
        question: String::new(),
        labels: vec![label.to_string()],
        note: None,
    }
}

/// Questions with the same text are answered by their position.
#[test]
fn answers_match_questions_by_position() {
    let questions = json!([{"question": "Same?"}, {"question": "Same?"}]);
    let answers = [answer(1, "second")];
    let fallback = fallback_text(&questions, &answers);
    assert!(fallback.contains("(no answer)"), "{fallback}");
    assert!(fallback.contains("second"), "{fallback}");
    let chosen = control_answers(&questions, &[answer(0, "first"), answer(1, "second")]);
    assert_eq!(chosen.get("Same?").map(String::as_str), Some("second"));
    assert_eq!(chosen.len(), 1);
}

/// Claude Code keeps its own flag spellings whatever the neutral wire names are.
#[test]
fn claude_flag_values_are_claudes_own_strings() {
    assert_eq!(PermissionMode::DontAsk.legacy_wire_str(), DONT_ASK_FLAG);
    assert_eq!(PermissionMode::Bypass.legacy_wire_str(), BYPASS_FLAG);
    assert_eq!(PermissionMode::Default.legacy_wire_str(), MODE);
    assert_eq!(
        neutral_mode_name(DONT_ASK_FLAG.to_string()),
        "deny_unlisted"
    );
    assert_eq!(neutral_mode_name("future".to_string()), "future");
}

struct MissingProgramRunner;

impl aidp_core::process_runner::ProcessRunner for MissingProgramRunner {
    fn output(&self, _spec: &ProcessSpec) -> std::io::Result<std::process::Output> {
        Err(std::io::Error::other("unused"))
    }
    fn spawn(&self, _spec: &ProcessSpec) -> std::io::Result<Box<dyn SpawnedChild>> {
        Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "cannot start claude: missing",
        ))
    }
}

#[test]
fn a_failed_spawn_keeps_its_cause_with_an_mcp_configuration() {
    let provider = ClaudeCodeProvider::new(Arc::new(MissingProgramRunner));
    let spec = AgentSpec {
        mcp_configuration: Some(Arc::new(
            serde_json::from_value(json!({ "servers": [] })).unwrap(),
        )),
        ..AgentSpec::default()
    };
    let Err(AgentError::Io(error)) = provider.start(spec) else {
        panic!("expected the spawn error");
    };
    assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
    assert_eq!(error.to_string(), "cannot start claude: missing");
}

struct LockProbe(PermissionCell, Arc<AtomicBool>);

impl Write for LockProbe {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.1.store(self.0.try_lock().is_ok(), Ordering::SeqCst);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_permission_reply_is_written_outside_the_permissions_lock() {
    let permissions: PermissionCell = Arc::new(Mutex::new(BTreeMap::from([(
        REQUEST_ID.to_string(),
        json!({}),
    )])));
    let unlocked = Arc::new(AtomicBool::new(false));
    let mut control = control_over(&RecordingWriter::default());
    control.permissions = permissions.clone();
    control.stdin = Arc::new(Mutex::new(Some(Box::new(LockProbe(
        permissions,
        unlocked.clone(),
    )))));
    control.reply_permission(REQUEST_ID, true).unwrap();
    assert!(unlocked.load(Ordering::SeqCst));
}

/// A reply that could not be written leaves the request pending.
#[test]
fn a_failed_permission_reply_keeps_the_request() {
    let control = control_over(&RecordingWriter::default());
    lock(&control.permissions).insert(REQUEST_ID.to_string(), json!({}));
    control.close_input().unwrap();
    assert!(control.reply_permission(REQUEST_ID, true).is_err());
    assert!(lock(&control.permissions).contains_key(REQUEST_ID));
}
