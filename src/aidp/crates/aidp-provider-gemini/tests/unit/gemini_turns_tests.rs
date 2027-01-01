use aidp_util::env::GEMINI_BIN_ENV;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::time::Duration;

use aidp_agents::{
    models::{
        agent_handle::AgentHandle,
        agent_spec::AgentSpec,
        enums::{agent_error::AgentError, permission_mode::PermissionMode},
    },
    AgentEvent, AgentImage, AgentProvider, ExitReason, ProviderEntry,
};
use aidp_testkit::models::turn::Turn;
use aidp_testkit::turn_runner::{failed_turn, TurnRunner};
use aidp_testkit::wait::{drain_until, wait_until};
use aidp_testkit::{env_guard::EnvGuard, temp_workspace::TempWorkspace};

use crate::models::GeminiProvider;
use aidp_agents::models::constants::child_process::PERSONA_SEPARATOR;

const SUCCESS: &str = include_str!("../fixtures/gemini/success.jsonl");
const SESSION_ID: &str = "6f1d1b52-0f34-4c63-9a57-1d2a3c4b5e60";
const PERSONA: &str = "You are the reviewer.";
const PROMPT: &str = "List the files";
const FOLLOW_UP: &str = "And the folders?";
const WAIT: Duration = Duration::from_secs(5);
const SILENCE: Duration = Duration::from_millis(300);
const CODE_AUTHENTICATION: i32 = 41;
const SHORT: Duration = Duration::from_millis(250);
const NEVER: Duration = Duration::from_secs(3600);
const KEY_VALUE: &str = "sk-gemini-0123456789";

struct Session {
    handle: AgentHandle,
    events: Receiver<AgentEvent>,
    runner: Arc<TurnRunner>,
    _workspace: TempWorkspace,
    _guard: EnvGuard,
}

fn session_with(tag: &str, runner: TurnRunner, spec: AgentSpec) -> Session {
    session_timed(tag, runner, spec, &ProviderEntry::default(), None)
}

fn session_timed(
    tag: &str,
    runner: TurnRunner,
    spec: AgentSpec,
    entry: &ProviderEntry,
    timeouts: Option<(Duration, Duration)>,
) -> Session {
    let workspace = TempWorkspace::new(tag);
    let binary = workspace.child("gemini-stub");
    std::fs::write(&binary, "").unwrap();
    let guard = EnvGuard::set(GEMINI_BIN_ENV, binary.to_str().unwrap());
    let runner = Arc::new(runner);
    let mut provider = GeminiProvider::new(runner.clone(), "gemini", "gemini", entry);
    if let Some((startup, inactivity)) = timeouts {
        provider = provider.with_timeouts(startup, inactivity);
    }
    provider.cli.listing.started.store(true, Ordering::SeqCst);
    let mut handle = provider.start(spec).unwrap();
    let events = handle.take_events();
    Session {
        handle,
        events,
        runner,
        _workspace: workspace,
        _guard: guard,
    }
}

fn session(tag: &str, turns: Vec<Turn>) -> Session {
    let runner = TurnRunner::new(turns);
    let spec = AgentSpec {
        work_dir: PathBuf::from("."),
        permission_mode: PermissionMode::Bypass,
        persona: Some(PERSONA.to_string()),
        ..AgentSpec::default()
    };
    session_with(tag, runner, spec)
}

fn timed_session(tag: &str, turns: Vec<Turn>, startup: Duration, inactivity: Duration) -> Session {
    let runner = TurnRunner::new(turns);
    let spec = AgentSpec {
        work_dir: PathBuf::from("."),
        permission_mode: PermissionMode::Bypass,
        ..AgentSpec::default()
    };
    session_timed(
        tag,
        runner,
        spec,
        &ProviderEntry::default(),
        Some((startup, inactivity)),
    )
}

fn turn_ended(event: &AgentEvent) -> bool {
    matches!(event, AgentEvent::TurnEnded { .. })
}

fn exited(event: &AgentEvent) -> bool {
    matches!(event, AgentEvent::Exited { .. })
}

/// New: a started session has no process and no event until the first prompt arrives.
#[test]
fn nothing_runs_before_the_first_prompt() {
    let session = session("gemini_turns_lazy", vec![Turn::new(SUCCESS, 0)]);
    assert!(session.events.recv_timeout(SILENCE).is_err());
    assert!(session.runner.specs.lock().unwrap().is_empty());
}

/// New: the prompt goes to the child's stdin with the persona in front, the events follow, and a
/// good turn leaves the session waiting: no exit is reported.
#[test]
fn a_good_turn_keeps_the_session_waiting() {
    let session = session("gemini_turns_first", vec![Turn::new(SUCCESS, 0)]);
    session.handle.send_prompt(PROMPT).unwrap();
    let events = drain_until(&session.events, WAIT, turn_ended);
    assert!(matches!(events[0], AgentEvent::SessionStarted { .. }));
    assert_eq!(session.runner.stdin_of(0), format!("{PERSONA}\n\n{PROMPT}"));
    assert!(!session.runner.args_of(0).contains(&"--resume".to_string()));
    assert!(session.events.recv_timeout(SILENCE).is_err());
}

/// A byte order mark before the first line, as a redirected Windows console writes it, is ignored.
#[test]
fn a_byte_order_mark_before_the_first_line_is_ignored() {
    let session = session(
        "gemini_turns_mark",
        vec![Turn::new(&format!("\u{feff}{SUCCESS}"), 0)],
    );
    session.handle.send_prompt(PROMPT).unwrap();
    let events = drain_until(&session.events, WAIT, turn_ended);
    assert!(matches!(events[0], AgentEvent::SessionStarted { .. }));
}

/// New: a second message starts a new process that resumes the provider session, without the persona.
#[test]
fn a_follow_up_resumes_the_provider_session() {
    let session = session(
        "gemini_turns_follow_up",
        vec![Turn::new(SUCCESS, 0), Turn::new(SUCCESS, 0)],
    );
    session.handle.send_prompt(PROMPT).unwrap();
    drain_until(&session.events, WAIT, turn_ended);
    session.handle.send_message(FOLLOW_UP, &[]).unwrap();
    drain_until(&session.events, WAIT, turn_ended);
    let args = session.runner.args_of(1);
    let resume = args
        .iter()
        .position(|argument| argument == "--resume")
        .unwrap();
    assert_eq!(args[resume + 1], SESSION_ID);
    assert_eq!(session.runner.stdin_of(1), FOLLOW_UP);
}

/// The working method is sent with the first turn only.
#[test]
fn the_working_method_is_sent_on_the_first_turn_only() {
    let runner = TurnRunner::new(vec![Turn::new(SUCCESS, 0), Turn::new(SUCCESS, 0)]);
    let spec = AgentSpec {
        work_dir: PathBuf::from("."),
        permission_mode: PermissionMode::Bypass,
        persona: Some(PERSONA.to_string()),
        ..AgentSpec::default()
    };
    let session = session_with("gemini_turns_method", runner, spec);
    session.handle.send_prompt(PROMPT).unwrap();
    drain_until(&session.events, WAIT, turn_ended);
    session.handle.send_message(FOLLOW_UP, &[]).unwrap();
    drain_until(&session.events, WAIT, turn_ended);
    assert_eq!(
        session.runner.stdin_of(0),
        format!("{PERSONA}{PERSONA_SEPARATOR}{PROMPT}")
    );
    assert_eq!(session.runner.stdin_of(1), FOLLOW_UP);
}

/// New: closing the input of a waiting session ends it completed, once; waiters learn the reason.
#[test]
fn closing_the_input_ends_a_waiting_session_completed() {
    let session = session("gemini_turns_close", vec![Turn::new(SUCCESS, 0)]);
    session.handle.send_prompt(PROMPT).unwrap();
    drain_until(&session.events, WAIT, turn_ended);
    session.handle.close_input().unwrap();
    let events = drain_until(&session.events, WAIT, exited);
    assert_eq!(
        events.last(),
        Some(&AgentEvent::Exited {
            code: Some(0),
            reason: ExitReason::Completed
        })
    );
    assert_eq!(session.handle.wait().unwrap(), ExitReason::Completed);
    assert!(matches!(
        session.handle.send_message(FOLLOW_UP, &[]),
        Err(AgentError::Io(_))
    ));
}

/// New: a close that arrives while the process still runs (the host closes on the turn end) ends
/// the session when the process exits, never before.
#[test]
fn closing_a_running_session_ends_it_with_the_process() {
    let session = session("gemini_turns_close_running", vec![Turn::new(SUCCESS, 0)]);
    session.handle.send_prompt(PROMPT).unwrap();
    session.handle.close_input().unwrap();
    let events = drain_until(&session.events, WAIT, exited);
    assert!(events.iter().any(turn_ended));
    assert_eq!(session.handle.wait().unwrap(), ExitReason::Completed);
}

/// Port of THEIRS `exit_41_fails_the_session_as_not_authenticated`, at the provider boundary:
/// the failed turn ends the session failed with the exit code.
#[test]
fn a_failed_process_ends_the_session_failed() {
    let session = session(
        "gemini_turns_failed",
        vec![Turn::new("", CODE_AUTHENTICATION)],
    );
    session.handle.send_prompt(PROMPT).unwrap();
    let events = drain_until(&session.events, WAIT, exited);
    assert!(events.iter().any(|event| matches!(
        event,
        AgentEvent::TurnEnded { is_error: true, result, .. } if result.starts_with("Gemini CLI is not authenticated")
    )));
    assert_eq!(
        events.last(),
        Some(&AgentEvent::Exited {
            code: Some(CODE_AUTHENTICATION),
            reason: ExitReason::Failed
        })
    );
}

/// Port of THEIRS `a_result_with_status_error_fails_the_session_with_the_message`.
#[test]
fn an_error_result_ends_the_session_failed_even_on_exit_zero() {
    let source = include_str!("../fixtures/gemini/result_error.jsonl");
    let session = session("gemini_turns_result_error", vec![Turn::new(source, 0)]);
    session.handle.send_prompt(PROMPT).unwrap();
    let events = drain_until(&session.events, WAIT, exited);
    assert_eq!(
        events.last(),
        Some(&AgentEvent::Exited {
            code: Some(0),
            reason: ExitReason::Failed
        })
    );
}

/// New: a message sent while a process still answers is refused, and the answer is not disturbed.
#[test]
fn a_message_during_a_turn_is_refused() {
    let session = session("gemini_turns_busy", vec![Turn::hanging()]);
    session.handle.send_prompt(PROMPT).unwrap();
    assert!(matches!(
        session.handle.send_message(FOLLOW_UP, &[]),
        Err(AgentError::Busy(_))
    ));
    session.handle.cancel().unwrap();
    drain_until(&session.events, WAIT, exited);
}

/// New: attachments are refused; the session keeps waiting.
#[test]
fn attachments_are_refused() {
    let session = session("gemini_turns_images", vec![Turn::new(SUCCESS, 0)]);
    let image = AgentImage {
        media_type: "image/png".to_string(),
        data_base64: String::new(),
    };
    assert!(matches!(
        session.handle.send_message("", &[image]),
        Err(AgentError::InvalidReply(_))
    ));
}

/// New: with no session id captured a follow-up cannot resume: it is refused and the session lives.
#[test]
fn a_follow_up_without_a_session_id_is_refused() {
    let session = session(
        "gemini_turns_no_id",
        vec![Turn::new(r#"{"type":"result","status":"success"}"#, 0)],
    );
    session.handle.send_prompt(PROMPT).unwrap();
    drain_until(&session.events, WAIT, turn_ended);
    assert!(matches!(
        session.handle.send_message(FOLLOW_UP, &[]),
        Err(AgentError::InvalidReply(_))
    ));
    session.handle.close_input().unwrap();
    drain_until(&session.events, WAIT, exited);
}

/// New: a cancel kills the running process and ends the session cancelled.
#[test]
fn cancel_kills_the_running_process() {
    let session = session("gemini_turns_cancel", vec![Turn::hanging()]);
    session.handle.send_prompt(PROMPT).unwrap();
    session.handle.cancel().unwrap();
    let events = drain_until(&session.events, WAIT, exited);
    assert!(matches!(
        events.last(),
        Some(AgentEvent::Exited {
            reason: ExitReason::Cancelled,
            ..
        })
    ));
    assert_eq!(session.runner.kills.load(Ordering::SeqCst), 1);
    assert_eq!(session.handle.wait().unwrap(), ExitReason::Cancelled);
}

/// New: a cancel of a waiting session ends it cancelled with nothing to kill.
#[test]
fn cancel_ends_a_waiting_session() {
    let session = session("gemini_turns_cancel_idle", vec![Turn::new(SUCCESS, 0)]);
    session.handle.send_prompt(PROMPT).unwrap();
    drain_until(&session.events, WAIT, turn_ended);
    wait_until("the process was never reaped", WAIT, || {
        session.runner.reaped.load(Ordering::SeqCst) > 0
    });
    session.handle.cancel().unwrap();
    drain_until(&session.events, WAIT, exited);
    assert_eq!(session.runner.kills.load(Ordering::SeqCst), 0);
    assert!(session.handle.cancel().is_ok());
}

/// New: an interrupt stops the process, ends its turn as interrupted (not failed) and keeps the session open.
#[test]
fn an_interrupt_keeps_the_session_open() {
    let session = session("gemini_turns_interrupt", vec![Turn::hanging()]);
    session.handle.send_prompt(PROMPT).unwrap();
    session.handle.interrupt().unwrap();
    let ended = drain_until(&session.events, WAIT, turn_ended);
    assert!(matches!(
        ended.last(),
        Some(AgentEvent::TurnEnded { is_error: false, subtype: Some(subtype), result, .. })
            if subtype == "interrupted" && result == "[interrupted by user]"
    ));
    assert!(session.events.recv_timeout(SILENCE).is_err());
    assert_eq!(session.runner.kills.load(Ordering::SeqCst), 1);
    session.handle.close_input().unwrap();
    let events = drain_until(&session.events, WAIT, exited);
    assert!(matches!(
        events.last(),
        Some(AgentEvent::Exited {
            reason: ExitReason::Completed,
            ..
        })
    ));
}

/// New: the controls that need a host refuse with the typed error.
#[test]
fn permission_and_question_controls_are_unsupported() {
    let session = session("gemini_turns_unsupported", Vec::new());
    assert!(matches!(
        session.handle.reply_permission("id", true),
        Err(AgentError::UnsupportedControl)
    ));
    assert!(matches!(
        session.handle.answer_question("id", &[]),
        Err(AgentError::UnsupportedControl)
    ));
}

/// New: a process that cannot start fails the session with the reason, and the call reports it.
#[test]
fn a_spawn_failure_ends_the_session_failed() {
    let runner = TurnRunner {
        refuse_spawn: Some("cannot start gemini"),
        ..TurnRunner::default()
    };
    let session = session_with("gemini_turns_spawn", runner, AgentSpec::default());
    assert!(session.handle.send_prompt(PROMPT).is_err());
    let events = drain_until(&session.events, WAIT, exited);
    assert!(events.iter().any(|event| matches!(
        event,
        AgentEvent::TurnEnded { is_error: true, result, .. } if result.contains("cannot start gemini")
    )));
}

/// New: the first process of a session resumed by the host passes the stored provider session id.
#[test]
fn the_first_process_of_a_resumed_session_resumes() {
    let runner = TurnRunner::new(vec![Turn::new(SUCCESS, 0)]);
    let spec = AgentSpec {
        resume_session_id: Some(SESSION_ID.to_string()),
        ..AgentSpec::default()
    };
    let session = session_with("gemini_turns_resume", runner, spec);
    session.handle.send_prompt(PROMPT).unwrap();
    drain_until(&session.events, WAIT, turn_ended);
    let args = session.runner.args_of(0);
    let resume = args
        .iter()
        .position(|argument| argument == "--resume")
        .unwrap();
    assert_eq!(args[resume + 1], SESSION_ID);
}

/// New: a CLI that prints nothing at startup (an authentication prompt) is killed and fails the
/// session with a hint about signing in and trusting the workspace.
#[test]
fn a_silent_startup_is_killed_and_fails_the_turn() {
    let session = timed_session("gemini_turns_startup", vec![Turn::hanging()], SHORT, NEVER);
    session.handle.send_prompt(PROMPT).unwrap();
    let events = drain_until(&session.events, WAIT, exited);
    let message = failed_turn(&events).expect("a failed turn");
    assert!(message.contains("`gemini`") && message.contains("GEMINI_CLI_TRUST_WORKSPACE"));
    assert!(matches!(
        events.last(),
        Some(AgentEvent::Exited {
            reason: ExitReason::Failed,
            ..
        })
    ));
    assert_eq!(session.runner.kills.load(Ordering::SeqCst), 1);
}

/// New: a process that spoke, then stalls past the inactivity timeout, is killed and fails the turn.
#[test]
fn a_stalled_turn_is_killed_and_fails_the_turn() {
    let init = format!("{}\n", SUCCESS.lines().next().unwrap());
    let session = timed_session(
        "gemini_turns_stall",
        vec![Turn::stalling(&init)],
        NEVER,
        SHORT,
    );
    session.handle.send_prompt(PROMPT).unwrap();
    let events = drain_until(&session.events, WAIT, exited);
    let message = failed_turn(&events).expect("a failed turn");
    assert!(message.contains("no output"), "{message}");
    assert!(!message.contains("authentication"), "{message}");
    assert_eq!(session.runner.kills.load(Ordering::SeqCst), 1);
}

/// New: a line that is not UTF-8 is decoded lossily; the turn is not cut short, so the result
/// that follows it (and its usage) still arrives.
#[test]
fn a_non_utf8_line_does_not_truncate_the_turn() {
    let mut bytes = Vec::new();
    for (index, line) in SUCCESS.lines().enumerate() {
        bytes.extend_from_slice(line.as_bytes());
        bytes.push(b'\n');
        if index == 0 {
            bytes.extend_from_slice(b"caf\xe9 \xff banner\n");
        }
    }
    let scripted = Turn {
        stdout: bytes,
        ..Turn::new("", 0)
    };
    let session = session("gemini_turns_lossy", vec![scripted]);
    session.handle.send_prompt(PROMPT).unwrap();
    let events = drain_until(&session.events, WAIT, turn_ended);
    assert!(events.iter().any(|event| matches!(
        event,
        AgentEvent::Log { line } if line.contains('\u{fffd}') && line.contains("banner")
    )));
    assert!(matches!(
        events.last(),
        Some(AgentEvent::TurnEnded { usage: Some(_), .. })
    ));
}

/// New: a grandchild that keeps stdout open after the CLI exited does not keep the turn pending.
#[test]
fn a_grandchild_holding_stdout_does_not_block_the_turn_end() {
    let lingering = Turn {
        linger: true,
        ..Turn::new(SUCCESS, 0)
    };
    let session = timed_session("gemini_turns_linger", vec![lingering], NEVER, NEVER);
    session.handle.send_prompt(PROMPT).unwrap();
    drain_until(&session.events, WAIT, turn_ended);
    session.handle.send_message(FOLLOW_UP, &[]).unwrap_err();
    session.handle.close_input().unwrap();
    drain_until(&session.events, WAIT, exited);
}

/// New: a provider session id that is not a safe identifier is dropped with a log line, and a
/// follow-up is refused instead of passing it to `--resume`.
#[test]
fn an_unsafe_provider_session_id_is_dropped() {
    let source = SUCCESS.replace(SESSION_ID, "--yolo");
    let session = session("gemini_turns_bad_id", vec![Turn::new(&source, 0)]);
    session.handle.send_prompt(PROMPT).unwrap();
    let events = drain_until(&session.events, WAIT, turn_ended);
    assert!(matches!(
        events[0],
        AgentEvent::SessionStarted {
            provider_session_id: None,
            ..
        }
    ));
    assert!(events.iter().any(
        |event| matches!(event, AgentEvent::Log { line } if line.contains("not a valid identifier"))
    ));
    assert!(matches!(
        session.handle.send_message(FOLLOW_UP, &[]),
        Err(AgentError::InvalidReply(_))
    ));
}

/// New: the values of the entry environment never leave the provider: not in events, not in the
/// failure message built from stderr.
#[test]
fn the_entry_secrets_are_masked_in_events_and_stderr() {
    let entry = ProviderEntry {
        env: [("GEMINI_API_KEY".to_string(), KEY_VALUE.to_string())].into(),
        ..ProviderEntry::default()
    };
    let leaking = Turn {
        stderr: format!("bad key {KEY_VALUE}"),
        ..Turn::new(
            &format!(r#"{{"type":"message","role":"assistant","content":"key {KEY_VALUE}"}}"#),
            1,
        )
    };
    let runner = TurnRunner::new(vec![leaking]);
    let session = session_timed(
        "gemini_turns_secrets",
        runner,
        AgentSpec::default(),
        &entry,
        None,
    );
    session.handle.send_prompt(PROMPT).unwrap();
    let events = drain_until(&session.events, WAIT, exited);
    let rendered = format!("{events:?}");
    assert!(!rendered.contains(KEY_VALUE), "{rendered}");
    assert!(rendered.contains("bad key <redacted>"), "{rendered}");
}
