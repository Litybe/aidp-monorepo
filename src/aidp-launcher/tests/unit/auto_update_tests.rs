use super::apply_body;

#[test]
fn the_apply_request_keeps_its_text() {
    assert_eq!(apply_body(), r#"{"when":"idle"}"#);
}
