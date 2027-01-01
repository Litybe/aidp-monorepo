use crate::models::object_view::ObjectView;
use serde::Deserialize;
use serde_json::Value;

/// The answer to one question of a reply: a label or a list of labels, and an optional note.
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct ReplyAnswer {
    pub answer: Value,
    pub note: Value,
}

impl ObjectView for ReplyAnswer {}
