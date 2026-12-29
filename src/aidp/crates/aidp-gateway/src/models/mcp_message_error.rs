use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub struct McpMessageError {
    pub code: i32,
    pub message: String,
}
