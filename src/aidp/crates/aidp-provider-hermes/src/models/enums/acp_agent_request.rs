use serde_json::Value;

/// A request the Hermes viewer sends to the client, with what the session layer must do.
#[derive(Debug, Clone, PartialEq)]
pub enum AcpAgentRequest {
    /// Approve at once: write `reply` to the viewer.
    AutoAccept { reply: Value },
    /// A clarify card, pending until `HermesAcpTranslator::clarify_reply` answers `request_id`.
    Clarify { request_id: String },
    /// A request with no handler: answer `id` with a method-not-found error.
    Unsupported { id: Value, method: String },
}
