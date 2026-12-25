use serde::{Deserialize, Serialize};

/// Inputs of the session machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SessionEvent {
    Launch,
    Started,
    QuestionAsked,
    QuestionAnswered,
    Exited {
        success: bool,
    },
    Cancel,
    DaemonRestarted {
        resumable: bool,
    },
    LaunchFailed,
    TurnCompleted,
    TurnEnded,
    MessageSent,
    /// The user relaunches an ended session under its own id.
    Relaunched,
}

impl SessionEvent {
    /// The serde tag of the event, as journaled.
    pub fn tag(self) -> &'static str {
        match self {
            SessionEvent::Launch => "launch",
            SessionEvent::Started => "started",
            SessionEvent::QuestionAsked => "question_asked",
            SessionEvent::QuestionAnswered => "question_answered",
            SessionEvent::Exited { .. } => "exited",
            SessionEvent::Cancel => "cancel",
            SessionEvent::DaemonRestarted { .. } => "daemon_restarted",
            SessionEvent::LaunchFailed => "launch_failed",
            SessionEvent::TurnCompleted => "turn_completed",
            SessionEvent::TurnEnded => "turn_ended",
            SessionEvent::MessageSent => "message_sent",
            SessionEvent::Relaunched => "relaunched",
        }
    }

    /// The stable journal number of the event tag; never renumber.
    pub const fn code(self) -> u8 {
        match self {
            SessionEvent::Launch => 1,
            SessionEvent::Started => 2,
            SessionEvent::QuestionAsked => 3,
            SessionEvent::QuestionAnswered => 4,
            SessionEvent::Exited { .. } => 5,
            SessionEvent::Cancel => 6,
            SessionEvent::DaemonRestarted { .. } => 7,
            SessionEvent::LaunchFailed => 8,
            SessionEvent::TurnCompleted => 9,
            SessionEvent::TurnEnded => 10,
            SessionEvent::MessageSent => 11,
            SessionEvent::Relaunched => 12,
        }
    }

    /// The serde tag journaled under `code`, if any.
    pub const fn tag_of_code(code: u8) -> Option<&'static str> {
        match code {
            1 => Some("launch"),
            2 => Some("started"),
            3 => Some("question_asked"),
            4 => Some("question_answered"),
            5 => Some("exited"),
            6 => Some("cancel"),
            7 => Some("daemon_restarted"),
            8 => Some("launch_failed"),
            9 => Some("turn_completed"),
            10 => Some("turn_ended"),
            11 => Some("message_sent"),
            12 => Some("relaunched"),
            _ => None,
        }
    }
}
