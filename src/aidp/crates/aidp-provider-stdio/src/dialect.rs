//! What a provider brings to the shared session.

use aidp_agents::{AgentEvent, AgentSpec};

use crate::models::session_messages::SessionMessages;

/// How one CLI is launched and read.
pub trait StdioDialect: 'static {
    type Translator: TurnTranslator;
    const MESSAGES: SessionMessages;

    /// The argv of `spec`; `resume` is the provider session to continue.
    fn args(spec: &AgentSpec, fixed_args: &[String], resume: Option<&str>) -> Vec<String>;

    /// The stdin text of one message; `persona` comes with the first one only.
    fn input(spec: &AgentSpec, persona: Option<&str>, message: &str) -> String;

    /// Whether a reported session id is safe to pass back on the command line.
    fn accepts_session_id(id: &str) -> bool {
        aidp_agents::identifier::is_safe_identifier(id)
    }
}

/// Turns the output of one process into neutral events.
pub trait TurnTranslator: Default {
    /// The events of one stdout line.
    fn translate(&mut self, line: &str) -> Vec<AgentEvent>;

    /// The events ending a turn the host cut off: pending text, then a failed turn with `message`.
    fn abort(&mut self, message: &str) -> Vec<AgentEvent>;

    /// The events ending a turn the user interrupted: pending text, then a turn that did not fail.
    fn interrupted(&mut self) -> Vec<AgentEvent>;

    /// The events closing a process that exited with `code`: pending text, then the turn end the
    /// CLI did not report. `silenced` (a cancel) adds none.
    fn finish(&mut self, code: Option<i32>, silenced: bool, stderr_tail: &str) -> Vec<AgentEvent>;

    /// True once a failed turn was reported, by the CLI or by its exit.
    fn failed(&self) -> bool;

    /// True when a reported success outweighs a failing exit code.
    fn succeeded(&self) -> bool {
        false
    }
}
