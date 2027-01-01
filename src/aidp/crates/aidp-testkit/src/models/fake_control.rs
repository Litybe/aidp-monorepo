use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use aidp_agents::{models::enums::agent_error::AgentError, AgentControl, AgentImage, ExitReason};

/// What a scripted agent does with each message it receives.
pub(crate) type MessageHook = Box<dyn Fn(&str) + Send + Sync>;

/// Controls of a scripted agent: cancel flag and worker thread.
pub(crate) struct FakeControl {
    pub(crate) cancelled: Arc<AtomicBool>,
    pub(crate) worker: Mutex<Option<JoinHandle<ExitReason>>>,
    pub(crate) outcome: Mutex<Option<ExitReason>>,
    pub(crate) on_message: Option<MessageHook>,
    pub(crate) messages: Arc<Mutex<Vec<String>>>,
}

impl AgentControl for FakeControl {
    fn cancel(&self) -> Result<(), AgentError> {
        self.cancelled.store(true, Ordering::SeqCst);
        Ok(())
    }

    fn reply_permission(&self, _id: &str, _allow: bool) -> Result<(), AgentError> {
        Ok(())
    }

    fn send_message(&self, text: &str, _images: &[AgentImage]) -> Result<(), AgentError> {
        self.messages
            .lock()
            .expect("messages lock")
            .push(text.to_string());
        if let Some(on_message) = &self.on_message {
            on_message(text);
        }
        Ok(())
    }

    fn close_input(&self) -> Result<(), AgentError> {
        Ok(())
    }

    fn wait(&self) -> Result<ExitReason, AgentError> {
        let mut outcome = self.outcome.lock().expect("outcome lock");
        if let Some(reason) = *outcome {
            return Ok(reason);
        }
        let worker = self.worker.lock().expect("worker lock").take();
        let reason = match worker {
            Some(handle) => handle
                .join()
                .map_err(|_| AgentError::Spawn("fake agent thread panicked".to_string()))?,
            None => ExitReason::Failed,
        };
        *outcome = Some(reason);
        Ok(reason)
    }
}
