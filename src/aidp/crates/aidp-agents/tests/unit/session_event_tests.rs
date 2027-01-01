use super::*;
use crate::models::session_event_view::SessionEventView;

#[test]
fn split_images_replaces_blocks_by_placeholder() {
    let output = json!([
        {"type": "text", "text": "ok"},
        {"type": "image", "source": {"type": "base64", "media_type": "image/png", "data": "AAAA"}},
        {"type": "image", "data": "BBBB", "mimeType": "image/gif"}
    ]);
    let (stripped, images) = split_images(&output);
    assert_eq!(images.len(), 2);
    assert_eq!(images[1].media_type, "image/gif");
    assert!(!stripped.to_string().contains("AAAA"));
    assert_eq!(stripped[1]["text"], "[image]");
    assert_eq!(split_images(&json!("plain")).1.len(), 0);
}

#[test]
fn the_view_reads_back_the_keys_a_session_event_is_written_with() {
    let tool = session_event(AgentEvent::ToolUse {
        id: "t1".into(),
        name: "Read".into(),
        input: json!({ "file_path": "a.rs" }),
    })
    .unwrap();
    let view = SessionEventView(&tool);
    assert_eq!(
        (view.kind(), view.name(), view.input()),
        (
            Some(SessionEventKind::ToolUse),
            Some("Read"),
            Some(&json!({ "file_path": "a.rs" }))
        )
    );
    let text = session_event(AgentEvent::Text { text: "hi".into() }).unwrap();
    assert_eq!(SessionEventView(&text).text(), Some("hi"));
}
