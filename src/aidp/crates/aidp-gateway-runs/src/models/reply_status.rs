use aidp_core::models::enums::envelope_status::EnvelopeStatus;
use serde::{Deserialize, Serialize};

/// The status of a reply: how the run reads it, and the text the agent wrote, unknown ones included.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub struct ReplyStatus {
    kind: EnvelopeStatus,
    text: String,
}

impl ReplyStatus {
    pub fn kind(&self) -> EnvelopeStatus {
        self.kind
    }
}

impl From<String> for ReplyStatus {
    fn from(text: String) -> Self {
        Self {
            kind: EnvelopeStatus::parse(&text),
            text,
        }
    }
}

impl From<&str> for ReplyStatus {
    fn from(text: &str) -> Self {
        Self::from(text.to_string())
    }
}

impl From<ReplyStatus> for String {
    fn from(status: ReplyStatus) -> Self {
        status.text
    }
}

impl PartialEq<&str> for ReplyStatus {
    fn eq(&self, text: &&str) -> bool {
        self.text == *text
    }
}
