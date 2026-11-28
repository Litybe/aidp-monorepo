use super::message_image::MessageImage;

/// A message the owner sends to a running agent: text and attached images.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UserMessage {
    pub text: Option<String>,
    pub images: Vec<MessageImage>,
}
