use super::{MessageRole, StreamMessageType};
use serde_json::json;

#[test]
fn stream_message_type_user_serializes_to_user() {
    assert_eq!(
        serde_json::to_value(StreamMessageType::User).unwrap(),
        json!("user")
    );
}

#[test]
fn message_role_user_serializes_to_user() {
    assert_eq!(
        serde_json::to_value(MessageRole::User).unwrap(),
        json!("user")
    );
}
