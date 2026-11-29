use crate::models::constants::hosted_permission::{
    HEADER_SUFFIX, INVALID_ANSWER_SUFFIX, INVALID_REQUEST_SUFFIX, QUESTION_PREFIX, QUESTION_SUFFIX,
};

/// The words of the permission prompt the gateway hosts for a provider, named after it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostedPermissionWording {
    provider: String,
}

impl HostedPermissionWording {
    /// The wording for the provider shown to users as `provider`.
    pub fn new(provider: impl Into<String>) -> Self {
        Self {
            provider: provider.into(),
        }
    }

    /// The question asked: it is also the key of the answer a client sends back.
    pub fn question(&self) -> String {
        format!("{QUESTION_PREFIX}{}{QUESTION_SUFFIX}", self.provider)
    }

    /// The header of the question.
    pub fn header(&self) -> String {
        format!("{}{HEADER_SUFFIX}", self.provider)
    }

    /// The refusal of a reply that is neither Allow nor Deny.
    pub fn invalid_answer(&self) -> String {
        format!("{}{INVALID_ANSWER_SUFFIX}", self.provider)
    }

    /// The refusal of a reply to a request no longer pending.
    pub fn invalid_request(&self) -> String {
        format!("{}{INVALID_REQUEST_SUFFIX}", self.provider)
    }
}
