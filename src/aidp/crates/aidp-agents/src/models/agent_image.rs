/// An image sent with a message: its media type and base64 payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentImage {
    pub media_type: String,
    pub data_base64: String,
}
