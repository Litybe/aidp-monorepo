use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use aidp_agents::{
    AgentError, AgentEvent, AgentHandle, AgentProvider, AgentSpec, Capabilities, ExitReason,
};

use crate::fake_provider_script::FakeScript;
use crate::fake_provider_script::FakeStep;
use crate::models::fake_control::{FakeControl, MessageHook};
pub use crate::models::fake_provider::FakeProvider;

const PROVIDER_ID: &str = "fake";
const CANCEL_POLL: Duration = Duration::from_millis(5);

/// Sleeps in short slices; returns false when cancelled meanwhile.
fn sleep_unless_cancelled(duration: Duration, cancelled: &AtomicBool) -> bool {
    let mut remaining = duration;
    while !remaining.is_zero() {
        if cancelled.load(Ordering::SeqCst) {
            return false;
        }
        let slice = remaining.min(CANCEL_POLL);
        thread::sleep(slice);
        remaining -= slice;
    }
    !cancelled.load(Ordering::SeqCst)
}

fn write_file(spec: &AgentSpec, path: &str, contents: &str) -> std::io::Result<()> {
    let target = spec.work_dir.join(path);
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(target, contents)
}

/// Plays the script and returns the exit reason it sent.
fn play(
    script: FakeScript,
    spec: AgentSpec,
    sender: Sender<AgentEvent>,
    cancelled: Arc<AtomicBool>,
) -> ExitReason {
    for step in script.steps {
        if cancelled.load(Ordering::SeqCst) {
            return finish(&sender, None, ExitReason::Cancelled);
        }
        match step {
            FakeStep::Emit(event) => {
                let _ = sender.send(event);
            }
            FakeStep::WriteFile { path, contents } => {
                if write_file(&spec, &path, &contents).is_err() {
                    return finish(&sender, None, ExitReason::Failed);
                }
            }
            FakeStep::Delay(duration) => {
                if !sleep_unless_cancelled(duration, &cancelled) {
                    return finish(&sender, None, ExitReason::Cancelled);
                }
            }
        }
    }
    let reason = if script.exit_code == 0 {
        ExitReason::Completed
    } else {
        ExitReason::Failed
    };
    finish(&sender, Some(script.exit_code), reason)
}

fn finish(sender: &Sender<AgentEvent>, code: Option<i32>, reason: ExitReason) -> ExitReason {
    let _ = sender.send(AgentEvent::Exited { code, reason });
    reason
}

impl AgentProvider for FakeProvider {
    fn id(&self) -> &str {
        PROVIDER_ID
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            resume: self.resume,
            ..Capabilities::default()
        }
    }

    fn start(&self, spec: AgentSpec) -> Result<AgentHandle, AgentError> {
        self.start_with(spec, ScriptSource::Fixed(self.script.clone()))
    }
}

impl FakeProvider {
    /// Starts an agent that plays the script `script_for` returns for its first message.
    pub fn start_on_prompt(
        &self,
        spec: AgentSpec,
        script_for: impl Fn(&str) -> FakeScript + Send + Sync + 'static,
    ) -> Result<AgentHandle, AgentError> {
        self.start_with(spec, ScriptSource::OnPrompt(Box::new(script_for)))
    }

    fn start_with(&self, spec: AgentSpec, source: ScriptSource) -> Result<AgentHandle, AgentError> {
        self.launched
            .lock()
            .expect("launched lock")
            .push(spec.clone());
        let (sender, receiver) = channel();
        let cancelled = Arc::new(AtomicBool::new(false));
        let (script_sender, script_receiver) = channel();
        let on_message: Option<MessageHook> = match source {
            ScriptSource::Fixed(script) => {
                let _ = script_sender.send(script);
                None
            }
            ScriptSource::OnPrompt(script_for) => {
                let script_sender = Mutex::new(Some(script_sender));
                Some(Box::new(move |text: &str| {
                    if let Some(script_sender) = script_sender.lock().expect("script lock").take() {
                        let _ = script_sender.send(script_for(text));
                    }
                }))
            }
        };
        let worker = {
            let cancelled = Arc::clone(&cancelled);
            thread::spawn(move || {
                let Some(script) = await_script(&script_receiver, &cancelled) else {
                    return finish(&sender, None, ExitReason::Cancelled);
                };
                play(script, spec, sender, cancelled)
            })
        };
        let control = FakeControl {
            cancelled,
            worker: Mutex::new(Some(worker)),
            outcome: Mutex::new(None),
            on_message,
            messages: Arc::clone(&self.messages),
        };
        Ok(AgentHandle::new(receiver, Box::new(control)))
    }
}

enum ScriptSource {
    Fixed(FakeScript),
    OnPrompt(Box<dyn Fn(&str) -> FakeScript + Send + Sync>),
}

/// Waits for the script of the agent; `None` when it is cancelled first.
fn await_script(script: &Receiver<FakeScript>, cancelled: &AtomicBool) -> Option<FakeScript> {
    loop {
        match script.recv_timeout(CANCEL_POLL) {
            Ok(script) => return Some(script),
            Err(RecvTimeoutError::Timeout) if !cancelled.load(Ordering::SeqCst) => {}
            Err(_) => return None,
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/fake_provider_tests.rs"]
mod fake_provider_tests;
