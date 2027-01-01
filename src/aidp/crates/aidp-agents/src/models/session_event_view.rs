use serde_json::Value;

use crate::models::enums::session_event_kind::SessionEventKind;

/// The payload keys of a session event, read from its stored JSON; an absent or mistyped one is `None`.
#[derive(Clone, Copy)]
pub struct SessionEventView<'a>(pub &'a Value);

impl<'a> SessionEventView<'a> {
    pub fn kind_label(self) -> &'a str {
        self.str_at("kind").unwrap_or_default()
    }

    pub fn kind(self) -> Option<SessionEventKind> {
        SessionEventKind::from_label(self.kind_label())
    }

    pub fn text(self) -> Option<&'a str> {
        self.str_at("text")
    }

    pub fn result(self) -> Option<&'a str> {
        self.str_at("result")
    }

    pub fn subtype(self) -> Option<&'a str> {
        self.str_at("subtype")
    }

    pub fn path(self) -> Option<&'a str> {
        self.str_at("path")
    }

    pub fn name(self) -> Option<&'a str> {
        self.str_at("name")
    }

    pub fn input(self) -> Option<&'a Value> {
        self.0.get("input")
    }

    pub fn is_error(self) -> bool {
        self.0.get("isError").and_then(Value::as_bool) == Some(true)
    }

    /// Epoch milliseconds the event was logged at.
    pub fn at(self) -> Option<u64> {
        self.0.get("ts").and_then(Value::as_u64)
    }

    fn str_at(self, key: &str) -> Option<&'a str> {
        self.0.get(key).and_then(Value::as_str)
    }
}
