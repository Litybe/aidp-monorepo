//! One-prompt processes chained into a session: each message runs `hermes` once, resuming the
//! provider session; the session only ends on a failure, a close or a cancel.

use std::io::{BufRead, BufReader, Read, Write};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use aidp_agents::redact::{redact_event, redact_text};
use aidp_agents::{AgentControl, AgentError, AgentEvent, AgentImage, ExitReason};
use aidp_core::sync::lock;

use crate::hermes_events::tail_chars;
use crate::hermes_launch::{
    hermes_args, hermes_first_persona, hermes_process_spec, hermes_prompt, with_denied_mcp_note,
};
use crate::models::constants::hermes_launch::{
    EXIT_GRACE, PUMP_POLL, STDERR_READ_BYTES, STDERR_TAIL_CHARS,
};
use crate::models::constants::hermes_messages::{
    IMAGES_UNSUPPORTED_MESSAGE, INACTIVITY_MESSAGE, INPUT_CLOSED_MESSAGE, NO_SESSION_MESSAGE,
    NO_STDOUT_MESSAGE, PROMPT_WRITE_LOG_MESSAGE, SESSION_ID_DROPPED_LOG, STARTUP_SILENCE_MESSAGE,
    STDERR_LOG_MESSAGE, TURN_RUNNING_MESSAGE,
};
use crate::models::constants::hermes_stream::ERROR_SUBTYPE;
use crate::models::enums::HermesPhase;
use crate::models::{HermesControl, HermesSession, HermesTranslator, HermesTurnState};

const CHILD_EXIT_POLL_INTERVAL: Duration = Duration::from_millis(100);
const FOLLOW_UP_WAIT: Duration = Duration::from_secs(2);

fn closed_input() -> AgentError {
    AgentError::Io(std::io::Error::new(
        std::io::ErrorKind::BrokenPipe,
        INPUT_CLOSED_MESSAGE,
    ))
}

/// Waits for the child to exit, holding its mutex only for each poll so a cancel can still kill it.
fn wait_for_child(session: &HermesSession) -> Option<i32> {
    loop {
        let polled = {
            let mut guard = lock(&session.child);
            let running = guard.as_mut()?;
            let polled = running.try_wait();
            if !matches!(polled, Ok(None)) {
                guard.take();
            }
            polled
        };
        match polled {
            Ok(Some(code)) => return Some(code),
            Ok(None) => thread::sleep(CHILD_EXIT_POLL_INTERVAL),
            Err(_) => return None,
        }
    }
}

/// Keeps the end of the child's stderr, draining it so the child never blocks on it.
pub(crate) fn collect_stderr(
    stderr: Box<dyn Read + Send>,
    secrets: Vec<String>,
) -> JoinHandle<String> {
    collect_stderr_lines(stderr, secrets, |_| {})
}

/// Like [`collect_stderr`], handing every complete line to `on_line` as it arrives.
pub(crate) fn collect_stderr_lines(
    mut stderr: Box<dyn Read + Send>,
    secrets: Vec<String>,
    mut on_line: impl FnMut(&str) + Send + 'static,
) -> JoinHandle<String> {
    thread::spawn(move || {
        let mut tail = String::new();
        let mut pending = String::new();
        let mut chunk = vec![0u8; STDERR_READ_BYTES];
        loop {
            match stderr.read(&mut chunk) {
                Ok(0) | Err(_) => break,
                Ok(count) => {
                    let text = String::from_utf8_lossy(&chunk[..count]);
                    tail.push_str(&text);
                    tail = tail_chars(&tail, STDERR_TAIL_CHARS);
                    pending.push_str(&text);
                    while let Some(end) = pending.find('\n') {
                        let line: String = pending.drain(..=end).collect();
                        on_line(line.trim_end());
                    }
                }
            }
        }
        let tail = redact_text(&secrets, &tail);
        tracing::debug!(stderr = %tail, "{STDERR_LOG_MESSAGE}");
        tail
    })
}

impl HermesSession {
    fn send(&self, event: AgentEvent) {
        let _ = self.events.send(redact_event(&self.secrets, event));
    }

    /// Records the session end once: the exit event, the waiters and the senders blocked on a turn.
    fn end(&self, state: &mut HermesTurnState, code: Option<i32>, reason: ExitReason) {
        state.phase = HermesPhase::Ended;
        *lock(&self.exit.reason) = Some(reason);
        self.exit.ended.notify_all();
        self.changed.notify_all();
        self.send(AgentEvent::Exited { code, reason });
    }

    /// Passes one translated event on, keeping the provider session id and the turn-end mark.
    fn forward(&self, event: AgentEvent) {
        let mut state = lock(&self.state);
        let mut event = event;
        let mut dropped = false;
        match &mut event {
            AgentEvent::SessionStarted {
                provider_session_id,
                ..
            } => match provider_session_id.take() {
                Some(id) if crate::hermes_launch::is_hermes_session_id(&id) => {
                    state.provider_session_id = Some(id.clone());
                    *provider_session_id = Some(id);
                }
                Some(_) => dropped = true,
                None => {}
            },
            AgentEvent::TurnEnded { .. } => state.turn_reported = true,
            _ => {}
        }
        drop(state);
        self.send(event);
        if dropped {
            self.send(AgentEvent::Log {
                line: SESSION_ID_DROPPED_LOG.to_string(),
            });
        }
    }

    /// Decides what follows a process that exited with `code`: the end of the session, or the wait for the next message.
    fn settle(&self, code: Option<i32>, turn_failed: bool, succeeded: bool) {
        let mut state = lock(&self.state);
        state.turn_reported = false;
        let interrupted = std::mem::take(&mut state.interrupted);
        if state.cancelled {
            self.end(&mut state, code, ExitReason::Cancelled);
        } else if !interrupted && (turn_failed || (code != Some(0) && !succeeded)) {
            self.end(&mut state, code, ExitReason::Failed);
        } else if state.closing {
            self.end(&mut state, Some(0), ExitReason::Completed);
        } else {
            state.phase = HermesPhase::Idle;
            self.changed.notify_all();
        }
    }

    /// Runs one process for `message`; `state` is held by the caller, which has checked the phase.
    fn start_turn(
        self: &Arc<Self>,
        state: &mut HermesTurnState,
        message: &str,
    ) -> Result<(), AgentError> {
        let first = !state.prompted;
        let (resume, persona) = if first {
            (
                self.spec.resume_session_id.clone(),
                hermes_first_persona(&self.spec),
            )
        } else {
            let id = state
                .provider_session_id
                .clone()
                .ok_or_else(|| AgentError::Config(NO_SESSION_MESSAGE.to_string()))?;
            (Some(id), None)
        };
        let args = hermes_args(&self.spec, &self.fixed_args, resume.as_deref());
        let process = hermes_process_spec(
            &self.program,
            args,
            &self.spec.work_dir,
            &self.env,
            &self.spec.env_remove,
        );
        let mut child = match self.runner.spawn(&process) {
            Ok(child) => child,
            Err(error) => return Err(self.fail_start(state, AgentError::Io(error))),
        };
        let stderr = child
            .take_stderr()
            .map(|stderr| collect_stderr(stderr, self.secrets.clone()));
        let (Some(stdout), stdin) = (child.take_stdout(), child.take_stdin()) else {
            let _ = child.kill();
            let error = AgentError::Spawn(NO_STDOUT_MESSAGE.to_string());
            return Err(self.fail_start(state, error));
        };
        *lock(&self.child) = Some(child);
        state.prompted = true;
        state.phase = HermesPhase::Running;
        state.turn_reported = false;
        let session = self.clone();
        thread::spawn(move || pump(&session, stdout, stderr));
        if let Some(mut stdin) = stdin {
            let prompt = hermes_prompt(
                persona.as_deref(),
                &with_denied_mcp_note(&self.spec, message),
            );
            thread::spawn(move || {
                let written = stdin
                    .write_all(prompt.as_bytes())
                    .and_then(|()| stdin.flush());
                if let Err(error) = written {
                    tracing::warn!(%error, "{PROMPT_WRITE_LOG_MESSAGE}");
                }
            });
        }
        Ok(())
    }

    /// A process that cannot start ends the session failed, with the reason as its last turn.
    fn fail_start(&self, state: &mut HermesTurnState, error: AgentError) -> AgentError {
        self.send(AgentEvent::TurnEnded {
            is_error: true,
            subtype: Some(ERROR_SUBTYPE.to_string()),
            result: error.to_string(),
            cost_usd: None,
            usage: None,
            duration_ms: None,
        });
        self.end(state, None, ExitReason::Failed);
        error
    }

    fn kill_child(&self) -> Result<(), AgentError> {
        match lock(&self.child).as_mut() {
            Some(child) => Ok(child.kill_tree()?),
            None => Ok(()),
        }
    }

    fn lock_state(&self) -> MutexGuard<'_, HermesTurnState> {
        lock(&self.state)
    }
}

/// Sends each stdout line, as bytes, until the stream ends; the pump decodes them.
pub(crate) fn read_lines(stdout: Box<dyn Read + Send>, lines: mpsc::Sender<Vec<u8>>) {
    thread::spawn(move || {
        let mut reader = BufReader::new(stdout);
        loop {
            let mut line = Vec::new();
            match reader.read_until(b'\n', &mut line) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    if lines.send(line).is_err() {
                        break;
                    }
                }
            }
        }
    });
}

/// True once the direct child exited, without taking it from the session.
fn child_exited(session: &HermesSession) -> bool {
    lock(&session.child)
        .as_mut()
        .is_none_or(|child| matches!(child.try_wait(), Ok(Some(_)) | Err(_)))
}

/// Translates one stdout line, as bytes, and forwards its events; a blank line is skipped.
fn forward_line(session: &Arc<HermesSession>, translator: &mut HermesTranslator, bytes: &[u8]) {
    let line = String::from_utf8_lossy(bytes);
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return;
    }
    for event in translator.translate(trimmed) {
        session.forward(event);
    }
}

/// Reads stdout until it ends, the child has been gone for the grace period, or it stays silent
/// too long (then the process tree is killed); returns the message of a silence.
fn read_turn(
    session: &Arc<HermesSession>,
    stdout: Box<dyn Read + Send>,
    translator: &mut HermesTranslator,
) -> Option<&'static str> {
    let (sender, lines) = mpsc::channel();
    read_lines(stdout, sender);
    let mut last_output = Instant::now();
    let mut heard = false;
    let mut exited_at: Option<Instant> = None;
    loop {
        match lines.recv_timeout(PUMP_POLL) {
            Ok(bytes) => {
                heard = true;
                last_output = Instant::now();
                forward_line(session, translator, &bytes);
            }
            Err(RecvTimeoutError::Disconnected) => return None,
            Err(RecvTimeoutError::Timeout) => {
                if exited_at.is_none() && child_exited(session) {
                    exited_at = Some(Instant::now());
                }
                if exited_at.is_some_and(|at| at.elapsed() >= EXIT_GRACE) {
                    while let Ok(bytes) = lines.try_recv() {
                        forward_line(session, translator, &bytes);
                    }
                    return None;
                }
                let (limit, message) = if heard {
                    (session.inactivity_timeout, INACTIVITY_MESSAGE)
                } else {
                    (session.startup_timeout, STARTUP_SILENCE_MESSAGE)
                };
                if exited_at.is_none() && last_output.elapsed() >= limit {
                    let _ = session.kill_child();
                    return Some(message);
                }
            }
        }
    }
}

/// Reads stdout, then settles the session; send failures mean the consumer left.
fn pump(
    session: &Arc<HermesSession>,
    stdout: Box<dyn Read + Send>,
    stderr: Option<JoinHandle<String>>,
) {
    let mut translator = HermesTranslator::default();
    let silence = read_turn(session, stdout, &mut translator);
    let code = wait_for_child(session);
    let stderr_tail = stderr
        .and_then(|collector| collector.join().ok())
        .unwrap_or_default();
    let (cancelled, interrupted) = {
        let state = session.lock_state();
        (state.cancelled, state.interrupted)
    };
    let events = match silence {
        Some(message) => translator.abort(message),
        None if cancelled => translator.finish(code, true, &stderr_tail),
        None if interrupted => translator.interrupted(),
        None => translator.finish(code, false, &stderr_tail),
    };
    for event in events {
        session.forward(event);
    }
    session.settle(code, translator.failed(), translator.succeeded());
}

impl AgentControl for HermesControl {
    fn cancel(&self) -> Result<(), AgentError> {
        let session = &self.session;
        let mut state = session.lock_state();
        state.cancelled = true;
        match state.phase {
            HermesPhase::Running => session.kill_child(),
            HermesPhase::Waiting | HermesPhase::Idle => {
                session.end(&mut state, None, ExitReason::Cancelled);
                Ok(())
            }
            HermesPhase::Ended => Ok(()),
        }
    }

    fn reply_permission(&self, _id: &str, _allow: bool) -> Result<(), AgentError> {
        Err(AgentError::UnsupportedControl)
    }

    fn wait(&self) -> Result<ExitReason, AgentError> {
        let exit = &self.session.exit;
        let mut reason = lock(&exit.reason);
        loop {
            if let Some(reason) = *reason {
                return Ok(reason);
            }
            reason = exit
                .ended
                .wait(reason)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
        }
    }

    fn send_message(&self, text: &str, images: &[AgentImage]) -> Result<(), AgentError> {
        if !images.is_empty() {
            return Err(AgentError::Config(IMAGES_UNSUPPORTED_MESSAGE.to_string()));
        }
        let session = &self.session;
        let (mut state, _) = session
            .changed
            .wait_timeout_while(session.lock_state(), FOLLOW_UP_WAIT, |state| {
                state.phase == HermesPhase::Running && state.turn_reported
            })
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        match state.phase {
            HermesPhase::Ended => Err(closed_input()),
            HermesPhase::Running => Err(AgentError::Config(TURN_RUNNING_MESSAGE.to_string())),
            HermesPhase::Waiting | HermesPhase::Idle => session.start_turn(&mut state, text),
        }
    }

    fn interrupt(&self) -> Result<(), AgentError> {
        let session = &self.session;
        let mut state = session.lock_state();
        if state.phase != HermesPhase::Running {
            return Ok(());
        }
        state.interrupted = true;
        session.kill_child()
    }

    fn close_input(&self) -> Result<(), AgentError> {
        let session = &self.session;
        let mut state = session.lock_state();
        match state.phase {
            HermesPhase::Running => state.closing = true,
            HermesPhase::Waiting | HermesPhase::Idle => {
                session.end(&mut state, Some(0), ExitReason::Completed);
            }
            HermesPhase::Ended => {}
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "../tests/unit/hermes_turns_tests.rs"]
mod tests;
