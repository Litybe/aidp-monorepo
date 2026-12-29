use serde::{Deserialize, Serialize};

/// Body of a `POST` activating one server for a session.
#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct McpHubEnableInput {
    pub server: String,
}
