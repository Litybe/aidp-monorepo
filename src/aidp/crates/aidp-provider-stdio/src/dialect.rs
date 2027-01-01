//! What a provider brings to the shared session.

use aidp_agents::models::enums::turn_subtype::TurnSubtype;
use aidp_agents::{models::agent_spec::AgentSpec, AgentEvent};
use aidp_util::text::strip_bom;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::models::constants::child_process::INTERRUPTED_RESULT;
use crate::models::enums::exit_turn::ExitTurn;
use crate::models::reply_state::ReplyState;
use crate::models::session_messages::SessionMessages;
use crate::turn_events::turn_ended;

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
    /// The provider's typed stream events.
    type Event: DeserializeOwned;

    /// False when the last reply keeps its trailing blanks and a blank text is still shown.
    const TRIMS_REPLY: bool = true;

    /// The turn so far.
    fn reply(&self) -> &ReplyState;

    /// The turn so far, to update it.
    fn reply_mut(&mut self) -> &mut ReplyState;

    /// Buffers an assistant chunk and returns what it releases; `None` when `event` is not one.
    fn chunk(&mut self, event: &Self::Event) -> Option<Vec<AgentEvent>>;

    /// The events of a decoded event; `None` keeps an unknown one as it came.
    fn event(&mut self, event: Self::Event) -> Option<Vec<AgentEvent>>;

    /// The turn end owed by a process that exited with `code` before reporting a failure;
    /// `None` owes nothing.
    fn exit_turn(&mut self, code: Option<i32>, stderr_tail: &str) -> Option<ExitTurn>;

    /// The assistant text gathered since the last tool or result, as one message.
    fn flush(&mut self) -> Vec<AgentEvent> {
        let reply = self.reply_mut();
        let text = std::mem::take(&mut reply.pending_text);
        let shown = if Self::TRIMS_REPLY {
            text.trim_end()
        } else {
            text.as_str()
        };
        if shown.is_empty() {
            return Vec::new();
        }
        reply.last_reply = shown.to_string();
        vec![AgentEvent::Text { text }]
    }

    /// The events of one stdout line: a line that is not JSON becomes a log line, a message
    /// that is not a known event is kept as it is. Assistant chunks wait for the next event.
    fn translate(&mut self, line: &str) -> Vec<AgentEvent> {
        let line = strip_bom(line);
        let parsed = serde_json::from_str::<Value>(line).ok();
        let event = parsed
            .as_ref()
            .and_then(|value| serde_json::from_value::<Self::Event>(value.clone()).ok());
        if let Some(events) = event.as_ref().and_then(|event| self.chunk(event)) {
            return events;
        }
        let mut events = self.flush();
        match (parsed, event) {
            (None, _) => events.push(AgentEvent::Log {
                line: line.to_string(),
            }),
            (Some(Value::String(text)), _) => events.push(AgentEvent::Log { line: text }),
            (Some(value), None) => events.push(AgentEvent::Raw(value)),
            (Some(value), Some(event)) => match self.event(event) {
                Some(translated) => events.extend(translated),
                None => events.push(AgentEvent::Raw(value)),
            },
        }
        events
    }

    /// The events ending a turn the host cut off: pending text, then a failed turn with `message`.
    fn abort(&mut self, message: &str) -> Vec<AgentEvent> {
        let mut events = self.flush();
        let reply = self.reply_mut();
        if !reply.result_seen {
            reply.result_seen = true;
            reply.result_failed = true;
            events.push(turn_ended(message.to_string(), true, None, None));
        }
        events
    }

    /// The events ending a turn the user interrupted: pending text, then a turn that did not fail.
    fn interrupted(&mut self) -> Vec<AgentEvent> {
        let mut events = self.flush();
        let reply = self.reply_mut();
        if !reply.result_seen {
            reply.result_seen = true;
            events.push(AgentEvent::TurnEnded {
                is_error: false,
                subtype: Some(TurnSubtype::Interrupted.as_str().to_string()),
                result: INTERRUPTED_RESULT.to_string(),
                cost_usd: None,
                usage: None,
                duration_ms: None,
            });
        }
        events
    }

    /// The events closing a process that exited with `code`: pending text, then the turn end the
    /// CLI did not report. `silenced` (a cancel or an interrupt) adds none.
    fn finish(&mut self, code: Option<i32>, silenced: bool, stderr_tail: &str) -> Vec<AgentEvent> {
        let mut events = self.flush();
        if silenced || self.reply().result_failed {
            return events;
        }
        if let Some(end) = self.exit_turn(code, stderr_tail) {
            let (result, failed) = match end {
                ExitTurn::Reply(result) => (result, false),
                ExitTurn::Failed(message) => (message, true),
            };
            let reply = self.reply_mut();
            reply.result_seen = true;
            reply.result_failed = failed;
            events.push(turn_ended(result, failed, None, None));
        }
        events
    }

    /// True once a failed turn was reported, by the CLI or by its exit.
    fn failed(&self) -> bool {
        self.reply().result_failed
    }

    /// True once a successful result was reported: the exit code no longer decides.
    fn succeeded(&self) -> bool {
        self.reply().result_seen && !self.reply().result_failed
    }
}
