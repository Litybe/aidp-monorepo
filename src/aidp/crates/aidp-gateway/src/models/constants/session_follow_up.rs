//! Refusals of a reply to a session whose agent takes one prompt per process.

pub const NO_PROVIDER_SESSION: &str =
    "cannot continue the conversation: the provider reported no session id";
pub const TURN_RUNNING: &str = "a turn is running: wait for it to end before replying";
