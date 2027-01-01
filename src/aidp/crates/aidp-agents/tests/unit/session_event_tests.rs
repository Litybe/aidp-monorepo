use super::*;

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
