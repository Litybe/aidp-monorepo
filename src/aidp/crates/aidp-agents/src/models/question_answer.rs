use serde_json::Value;

/// The owner's answers to a question the agent asked, with the ids that route them back.
#[derive(Debug, Clone, PartialEq)]
pub struct QuestionAnswer {
    /// The host request the answer replies to, when the agent asked through one.
    pub request_id: Option<String>,
    /// The tool call that carried the question.
    pub tool_use_id: String,
    pub questions: Value,
    /// The answers by question text or index.
    pub answers: Value,
}
