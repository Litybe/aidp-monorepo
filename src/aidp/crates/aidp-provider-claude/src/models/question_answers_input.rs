use std::collections::BTreeMap;

use serde::Serialize;

/// The `updatedInput` that answers an `AskUserQuestion`: its questions and one string per answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct QuestionAnswersInput {
    pub questions: serde_json::Value,
    pub answers: BTreeMap<String, String>,
}
