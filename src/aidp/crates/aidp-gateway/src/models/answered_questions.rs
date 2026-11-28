use serde::Serialize;
use serde_json::{Map, Value};

/// The `updatedInput` allowing `AskUserQuestion`: its questions and the owner's answers.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AnsweredQuestions {
    pub questions: Value,
    pub answers: Map<String, Value>,
}
