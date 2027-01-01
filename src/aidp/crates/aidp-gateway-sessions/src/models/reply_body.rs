use crate::models::object_view::ObjectView;
use serde::{Deserialize, Deserializer};
use serde_json::Value;

/// The body of `POST /api/sessions/:id/reply`; a field of another type reads as absent.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ReplyBody {
    pub answers: Value,
    pub text: Value,
    /// Present even as `null`: a reply naming no pending question is stale.
    #[serde(deserialize_with = "present")]
    pub tool_use_id: Option<Value>,
}

impl ObjectView for ReplyBody {}

fn present<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Value>, D::Error> {
    Value::deserialize(deserializer).map(Some)
}

#[cfg(test)]
#[path = "../../tests/unit/reply_body_tests.rs"]
mod tests;
