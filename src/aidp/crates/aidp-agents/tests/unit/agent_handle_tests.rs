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

fn nothing_to_say() -> UserMessage {
    UserMessage::default()
}

fn nothing_to_answer() -> QuestionAnswer {
    QuestionAnswer {
        request_id: None,
        tool_use_id: String::new(),
        questions: serde_json::Value::Null,
        answers: serde_json::Value::Null,
    }
}

/// A control that implements no input operation refuses each with the typed error.
#[test]
fn input_operations_default_to_the_unsupported_error() {
    let (_, receiver) = mpsc::channel();
    let handle = AgentHandle::new(receiver, Box::new(NoControl));
    assert!(matches!(
        handle.send_message(&nothing_to_say()),
        Err(AgentError::UnsupportedControl)
    ));
    assert!(matches!(
        handle.answer_question(&nothing_to_answer()),
        Err(AgentError::UnsupportedControl)
    ));
    assert!(matches!(
        handle.interrupt(),
        Err(AgentError::UnsupportedControl)
    ));
    assert!(matches!(
        handle.close_input(),
        Err(AgentError::UnsupportedControl)
    ));
}

/// The parts of a handle keep the controls usable beside the event stream.
#[test]
fn into_parts_hands_out_the_events_and_the_shared_controls() {
    let (sender, receiver) = mpsc::channel();
    let handle = AgentHandle::new(receiver, Box::new(NoControl));
    sender
        .send(AgentEvent::Raw(serde_json::Value::Null))
        .unwrap();
    let (events, control) = handle.into_parts();
    assert!(events.try_recv().is_ok());
    assert!(control.cancel().is_ok());
}
