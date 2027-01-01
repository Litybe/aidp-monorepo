use crate::models::enums::{MessageRole, StreamMessageType};

#[test]
fn stream_json_spellings_are_frozen() {
    assert_eq!(MessageRole::LABELS, ["user"]);
    assert_eq!(
        StreamMessageType::LABELS,
        [
            "system",
            "rate_limit_event",
            "user",
            "assistant",
            "result",
            "control_request",
            "control_response",
        ]
    );
}
