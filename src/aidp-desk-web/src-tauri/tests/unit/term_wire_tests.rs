use super::input_body::InputBody;
use super::resize_body::ResizeBody;

#[test]
fn the_terminal_bodies_keep_their_text() {
    let input = serde_json::to_value(InputBody { b64: "aGk=".into() }).unwrap();
    assert_eq!(input.to_string(), r#"{"b64":"aGk="}"#);
    let resize = serde_json::to_value(ResizeBody { cols: 80, rows: 24 }).unwrap();
    assert_eq!(resize.to_string(), r#"{"cols":80,"rows":24}"#);
}
