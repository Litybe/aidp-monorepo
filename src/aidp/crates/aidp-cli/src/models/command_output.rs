use crate::models::payload::Payload;
use aidp_core::{models::enums::exit_status::ExitStatus, Format};

/// The result of a command: what to print, and how the process should end.
/// A command never prints; `failure` is reported by `main` after the payload.
pub struct CommandOutput {
    pub payload: Payload,
    pub diagnostics: Vec<String>,
    pub exit: Option<ExitStatus>,
    pub child_exit: Option<i32>,
    pub failure: Option<anyhow::Error>,
}

impl CommandOutput {
    pub fn empty() -> Self {
        Self {
            payload: Payload::Empty,
            diagnostics: Vec::new(),
            exit: None,
            child_exit: None,
            failure: None,
        }
    }

    pub fn text(text: impl Into<String>) -> Self {
        Self {
            payload: Payload::Text(text.into()),
            ..Self::empty()
        }
    }

    pub fn json(format: Option<Format>, value: serde_json::Value) -> Self {
        Self {
            payload: Payload::Json { value, format },
            ..Self::empty()
        }
    }

    #[cfg(test)]
    pub fn with_child_exit(mut self, code: i32) -> Self {
        self.child_exit = Some(code);
        self
    }

    pub fn with_exit(mut self, status: ExitStatus) -> Self {
        self.exit = Some(status);
        self
    }

    pub fn with_diagnostics(mut self, lines: Vec<String>) -> Self {
        self.diagnostics = lines;
        self
    }

    pub fn with_failure(mut self, error: anyhow::Error) -> Self {
        self.failure = Some(error);
        self
    }
}
