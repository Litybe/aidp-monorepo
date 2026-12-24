use serde::{Deserialize, Serialize};

/// One non-image file attached to a first message, as sent by the client.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchFile {
    pub filename: String,
    pub data_base64: String,
}
