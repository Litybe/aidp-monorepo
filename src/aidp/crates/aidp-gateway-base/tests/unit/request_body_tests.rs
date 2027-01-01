use super::*;
use serde_json::json;

#[derive(Debug, serde::Deserialize)]
struct Named {
    name: String,
}

#[test]
fn a_body_is_read_into_its_type() {
    let read: Named = parse_body(json!({ "name": "a" })).unwrap();
    assert_eq!(read.name, "a");
}

#[test]
fn a_wrong_body_is_a_400_prefixed_invalid_body() {
    let error = parse_body::<Named>(json!({})).unwrap_err();
    assert_eq!(
        error.reply(),
        (
            400,
            json!({ "error": "invalid body: missing field `name`", "code": "bad_request" })
        )
    );
}
