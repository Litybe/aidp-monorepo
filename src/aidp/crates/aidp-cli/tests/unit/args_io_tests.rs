use super::*;

#[test]
fn inputs_must_be_a_json_object() {
    assert!(parse_inputs_json(r#"{"target":"GH-1"}"#).is_ok());
    let error = parse_inputs_json("[1]").unwrap_err();
    assert!(error.to_string().contains("JSON object"));
}

#[test]
fn a_repeated_input_key_accumulates_into_an_array() {
    let mut map = Map::new();
    let pairs = [("a", "1"), ("a", "2")].map(|(k, v)| (k.to_string(), v.to_string()));
    apply_key_value_inputs(&mut map, &pairs);
    assert_eq!(map["a"], serde_json::json!(["1", "2"]));
}

#[test]
fn an_unreadable_source_is_named_in_the_error() {
    let error = read_arg_or_stdin("no-such-dir/body.md").unwrap_err();
    assert!(error.to_string().contains("no-such-dir/body.md"));
}
