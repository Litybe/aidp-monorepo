use serde::Deserialize;
use serde_json::Value;

/// The content of a transcript message: plain text, or blocks read one by one.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum TranscriptContent {
    Text(String),
    Blocks(Vec<Value>),
}
