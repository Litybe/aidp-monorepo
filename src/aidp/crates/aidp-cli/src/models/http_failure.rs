use std::fmt;

/// A daemon call that failed: its HTTP status, `None` when the daemon did not answer, and its message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpFailure {
    pub status: Option<u16>,
    pub message: String,
}

impl fmt::Display for HttpFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let status = self.status.unwrap_or_default();
        write!(formatter, "HTTP {status}: {}", self.message)
    }
}
