use crate::models::object_view::ObjectView;
use serde::Deserialize;
use serde_json::Value;

/// The text of one question as a provider asked it.
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct QuestionText {
    pub question: Value,
}

impl ObjectView for QuestionText {}
