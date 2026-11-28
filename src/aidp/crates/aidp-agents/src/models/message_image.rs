/// One base64 image attached to a user message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageImage {
    pub media_type: String,
    pub data_base64: String,
}
