use super::*;
use serde_json::{json, Value};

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

#[derive(Debug, Default, PartialEq, serde::Deserialize)]
struct Optional {
    name: Option<String>,
}

#[test]
fn only_null_takes_the_default_of_an_optional_body() {
    assert_eq!(
        parse_body_or_default::<Optional>(Value::Null).unwrap(),
        Optional::default()
    );
    for wrong in [json!([]), json!("a"), json!({ "name": 1 })] {
        let error = parse_body_or_default::<Optional>(wrong).unwrap_err();
        assert_eq!(error.reply().0, 400);
    }
}
