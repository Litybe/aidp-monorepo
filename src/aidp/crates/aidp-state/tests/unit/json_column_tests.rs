use super::*;
use serde::Deserialize;

#[derive(Serialize, Deserialize, Debug, PartialEq)]
struct Sample {
    name: String,
    tags: Vec<String>,
}

#[test]
fn json_text_round_trips() {
    let sample = Sample {
        name: "a".into(),
        tags: vec!["x".into(), "y".into()],
    };
    let text = to_json_text(&sample).unwrap();
    assert_eq!(from_json_text::<Sample>(&text).unwrap(), sample);
}

#[test]
fn invalid_json_text_is_an_error() {
    assert!(from_json_text::<Sample>("{").is_err());
}

#[test]
fn a_column_that_cannot_be_parsed_is_a_typed_error_with_its_cause() {
    let error = from_json_text::<Sample>("{").unwrap_err();
    assert_eq!(error.to_string(), "parsing a JSON column");
    let Some(crate::state_error::StateError::ParseJson(cause)) = error.downcast_ref() else {
        panic!("not a parse failure: {error:#}");
    };
    assert!(cause.is_eof());
}
