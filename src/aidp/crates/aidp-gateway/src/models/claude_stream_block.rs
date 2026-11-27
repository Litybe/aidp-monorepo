use serde::Serialize;
use serde_json::Value;

use super::enums::ContentBlockType;

/// One content block of a stream-json line, in the shape `claude` writes it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ClaudeStreamBlock {
    #[serde(rename = "type")]
    pub block_type: ContentBlockType,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_use_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_error: Option<bool>,
}

impl ClaudeStreamBlock {
    fn empty(block_type: ContentBlockType) -> Self {
        Self {
            block_type,
            text: None,
            id: None,
            name: None,
            input: None,
            tool_use_id: None,
            content: None,
            is_error: None,
        }
    }

    pub fn text(text: String) -> Self {
        Self {
            text: Some(text),
            ..Self::empty(ContentBlockType::Text)
        }
    }

    pub fn tool_use(id: String, name: String, input: Value) -> Self {
        Self {
            id: Some(id),
            name: Some(name),
            input: Some(input),
            ..Self::empty(ContentBlockType::ToolUse)
        }
    }

    pub fn tool_result(tool_use_id: String, content: String, is_error: bool) -> Self {
        Self {
            tool_use_id: Some(tool_use_id),
            content: Some(content),
            is_error: Some(is_error),
            ..Self::empty(ContentBlockType::ToolResult)
        }
    }
}
