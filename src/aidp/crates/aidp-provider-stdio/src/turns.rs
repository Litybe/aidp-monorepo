//! One-prompt processes chained into a session: each message runs the CLI once, resuming the
//! provider session; the session only ends on a failure, a close or a cancel.

use std::io::{Read, Write};
use std::marker::PhantomData;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::Instant;

use aidp_agents::redact::redact_event;
use aidp_agents::{AgentControl, AgentError, AgentEvent, AgentHandle, AgentImage, ExitReason};
use aidp_core::sync::lock;

use crate::dialect::{StdioDialect, TurnTranslator};
use crate::launch::{first_persona, process_spec};
use crate::models::constants::child_process::{
    ERROR_SUBTYPE, EXIT_GRACE, FOLLOW_UP_WAIT, INPUT_CLOSED_MESSAGE, NO_STDOUT_MESSAGE, PUMP_POLL,
};
use crate::models::enums::SessionPhase;
use crate::models::exit_signal::ExitSignal;
use crate::models::session_setup::SessionSetup;
use crate::models::stdio_control::StdioControl;
use crate::models::stdio_session::StdioSession;
use crate::models::turn_state::TurnState;
use crate::streams::{collect_stderr, read_lines, wait_for_child};

/// Opens a session with no process: each message, the first included, runs the CLI once.
pub fn start_session<D: StdioDialect>(setup: SessionSetup) -> AgentHandle {
    let (events, receiver) = mpsc::channel();
    let session = Arc::new(StdioSession::<D> {
        setup,
        events,
        state: Mutex::default(),
        changed: Condvar::new(),
        child: Mutex::new(None),
        exit: ExitSignal::default(),
        dialect: PhantomData,
    });
    AgentHandle::new(receiver, Box::new(StdioControl { session }))
}

fn closed_input() -> AgentError {
    AgentError::Io(std::io::Error::new(
        std::io::ErrorKind::BrokenPipe,
        INPUT_CLOSED_MESSAGE,
    ))
}

impl<D: StdioDialect> StdioSession<D> {
    fn send(&self, event: AgentEvent) {
        let _ = self.events.send(redact_event(&self.setup.secrets, event));
    }

    /// Records the session end once: the exit event, the waiters and the senders blocked on a turn.
    fn end(&self, state: &mut TurnState, code: Option<i32>, reason: ExitReason) {
        state.phase = SessionPhase::Ended;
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
                Some(id) if D::accepts_session_id(&id) => {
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
                line: D::MESSAGES.session_id_dropped.to_string(),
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
            state.phase = SessionPhase::Idle;
            self.changed.notify_all();
        }
    }

    /// Runs one process for `message`; `state` is held by the caller, which has checked the phase.
    fn start_turn(
        self: &Arc<Self>,
        state: &mut TurnState,
        message: &str,
    ) -> Result<(), AgentError> {
        let first = !state.prompted;
        let (resume, persona) = if first {
            (
                self.setup.spec.resume_session_id.clone(),
                first_persona(&self.setup.spec),
            )
        } else {
            let id = state
                .provider_session_id
                .clone()
                .ok_or_else(|| AgentError::Config(D::MESSAGES.no_session.to_string()))?;
            (Some(id), None)
        };
        let args = D::args(&self.setup.spec, &self.setup.fixed_args, resume.as_deref());
        let process = process_spec(
            &self.setup.program,
            args,
            &self.setup.spec.work_dir,
            &self.setup.env,
            &self.setup.spec.env_remove,
        );
        let mut child = match self.setup.runner.spawn(&process) {
            Ok(child) => child,
            Err(error) => return Err(self.fail_start(state, AgentError::Io(error))),
        };
        let stderr = child.take_stderr().map(|stderr| {
            collect_stderr(stderr, self.setup.secrets.clone(), D::MESSAGES.stderr_log)
        });
        let (Some(stdout), stdin) = (child.take_stdout(), child.take_stdin()) else {
            let _ = child.kill();
            let error = AgentError::Spawn(NO_STDOUT_MESSAGE.to_string());
            return Err(self.fail_start(state, error));
        };
        *lock(&self.child) = Some(child);
        state.prompted = true;
        state.phase = SessionPhase::Running;
        state.turn_reported = false;
        let session = self.clone();
        thread::spawn(move || pump(&session, stdout, stderr));
        if let Some(mut stdin) = stdin {
            let prompt = D::input(&self.setup.spec, persona.as_deref(), message);
            thread::spawn(move || {
                let written = stdin
                    .write_all(prompt.as_bytes())
                    .and_then(|()| stdin.flush());
                if let Err(error) = written {
                    tracing::warn!(%error, "{}", D::MESSAGES.prompt_write_log);
                }
            });
        }
        Ok(())
    }

    /// A process that cannot start ends the session failed, with the reason as its last turn.
    fn fail_start(&self, state: &mut TurnState, error: AgentError) -> AgentError {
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

    fn lock_state(&self) -> MutexGuard<'_, TurnState> {
        lock(&self.state)
    }
}

/// True once the direct child exited, without taking it from the session.
fn child_exited<D: StdioDialect>(session: &StdioSession<D>) -> bool {
    lock(&session.child)
        .as_mut()
        .is_none_or(|child| matches!(child.try_wait(), Ok(Some(_)) | Err(_)))
}

/// Translates one stdout line, as bytes, and forwards its events; a blank line is skipped.
fn forward_line<D: StdioDialect>(
    session: &Arc<StdioSession<D>>,
    translator: &mut D::Translator,
    bytes: &[u8],
) {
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
fn read_turn<D: StdioDialect>(
    session: &Arc<StdioSession<D>>,
    stdout: Box<dyn Read + Send>,
    translator: &mut D::Translator,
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
                    (session.setup.inactivity_timeout, D::MESSAGES.inactivity)
                } else {
                    (session.setup.startup_timeout, D::MESSAGES.startup_silence)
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
fn pump<D: StdioDialect>(
    session: &Arc<StdioSession<D>>,
    stdout: Box<dyn Read + Send>,
    stderr: Option<JoinHandle<String>>,
) {
    let mut translator = D::Translator::default();
    let silence = read_turn(session, stdout, &mut translator);
    let code = wait_for_child(&session.child);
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

impl<D: StdioDialect> AgentControl for StdioControl<D> {
    fn cancel(&self) -> Result<(), AgentError> {
        let session = &self.session;
        let mut state = session.lock_state();
        state.cancelled = true;
        match state.phase {
            SessionPhase::Running => session.kill_child(),
            SessionPhase::Waiting | SessionPhase::Idle => {
                session.end(&mut state, None, ExitReason::Cancelled);
                Ok(())
            }
            SessionPhase::Ended => Ok(()),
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
            return Err(AgentError::Config(
                D::MESSAGES.images_unsupported.to_string(),
            ));
        }
        let session = &self.session;
        let (mut state, _) = session
            .changed
            .wait_timeout_while(session.lock_state(), FOLLOW_UP_WAIT, |state| {
                state.phase == SessionPhase::Running && state.turn_reported
            })
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        match state.phase {
            SessionPhase::Ended => Err(closed_input()),
            SessionPhase::Running => Err(AgentError::Config(D::MESSAGES.turn_running.to_string())),
            SessionPhase::Waiting | SessionPhase::Idle => session.start_turn(&mut state, text),
        }
    }

    fn interrupt(&self) -> Result<(), AgentError> {
        let session = &self.session;
        let mut state = session.lock_state();
        if state.phase != SessionPhase::Running {
            return Ok(());
        }
        state.interrupted = true;
        session.kill_child()
    }

    fn close_input(&self) -> Result<(), AgentError> {
        let session = &self.session;
        let mut state = session.lock_state();
        match state.phase {
            SessionPhase::Running => state.closing = true,
            SessionPhase::Waiting | SessionPhase::Idle => {
                session.end(&mut state, Some(0), ExitReason::Completed);
            }
            SessionPhase::Ended => {}
        }
        Ok(())
    }
}
