use serde::Serialize;

#[derive(Serialize)]
pub struct McpCursorParams {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
}
