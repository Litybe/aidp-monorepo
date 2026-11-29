use std::sync::mpsc;

use super::*;

struct NoControl;

impl AgentControl for NoControl {
    fn cancel(&self) -> Result<(), AgentError> {
        Ok(())
    }

    fn reply_permission(&self, _id: &str, _allow: bool) -> Result<(), AgentError> {
        Ok(())
    }

    fn wait(&self) -> Result<ExitReason, AgentError> {
        Ok(ExitReason::Completed)
    }
}

/// Taking the events yields the queued event and leaves a closed stream behind.
#[test]
fn take_events_moves_the_stream_out() {
    let (sender, receiver) = mpsc::channel();
    let mut handle = AgentHandle::new(receiver, Box::new(NoControl));
    sender
        .send(AgentEvent::Raw(serde_json::Value::Null))
        .unwrap();
    let taken = handle.take_events();
    assert!(matches!(
        taken.try_recv(),
        Ok(AgentEvent::Raw(serde_json::Value::Null))
    ));
    assert_eq!(
        handle.events().try_recv(),
        Err(mpsc::TryRecvError::Disconnected)
    );
}

/// A control that implements only the required methods refuses every optional one.
#[test]
fn optional_controls_are_unsupported_by_default() {
    let (_sender, receiver) = mpsc::channel();
    let handle = AgentHandle::new(receiver, Box::new(NoControl));
    assert!(matches!(
        handle.send_message("text", &[]),
        Err(AgentError::UnsupportedControl)
    ));
    assert!(matches!(
        handle.interrupt(),
        Err(AgentError::UnsupportedControl)
    ));
    assert!(matches!(
        handle.answer_question("id", &[]),
        Err(AgentError::UnsupportedControl)
    ));
    assert!(matches!(
        handle.close_input(),
        Err(AgentError::UnsupportedControl)
    ));
}
