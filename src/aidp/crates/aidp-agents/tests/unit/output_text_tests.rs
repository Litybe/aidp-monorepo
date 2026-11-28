use super::*;
use serde_json::json;

#[test]
fn strings_stay_as_is_null_is_empty_and_other_values_are_json() {
    assert_eq!(output_text(&json!("done")), "done");
    assert_eq!(output_text(&Value::Null), "");
    assert_eq!(
        output_text(&json!([{"type": "text"}])),
        r#"[{"type":"text"}]"#
    );
}
