/// A question `claude` asked and has not had answered: its id, its questions and the control request to reply to.
#[derive(Debug, Clone, PartialEq)]
pub struct ClaudeQuestionState {
    pub id: String,
    pub control_request_id: Option<String>,
    pub questions: serde_json::Value,
}
