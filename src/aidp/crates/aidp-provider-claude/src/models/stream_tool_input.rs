use serde::Deserialize;
use serde_json::Value;

/// The keys read from a tool input, one of its todos or one of its questions.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct StreamToolInput {
    #[serde(deserialize_with = "crate::claude_stream::lenient")]
    pub todos: Option<Vec<Value>>,
    pub content: Value,
    pub subject: Value,
    #[serde(rename = "taskId")]
    pub task_id: Value,
    pub status: Value,
    #[serde(deserialize_with = "crate::claude_stream::present")]
    pub questions: Option<Value>,
    pub question: Value,
}
