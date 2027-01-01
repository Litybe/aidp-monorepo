use super::*;
use crate::models::question_text::QuestionText;
use crate::models::reply_answer::ReplyAnswer;
use serde_json::json;

#[test]
fn a_reply_reads_each_field_apart_from_the_type_of_the_others() {
    let body = ReplyBody::of(&json!({ "text": 3, "answers": "no", "extra": true }));
    assert_eq!((body.text, body.answers), (json!(3), json!("no")));
    assert_eq!(body.tool_use_id, None);
}

#[test]
fn a_null_tool_use_id_is_not_an_absent_one() {
    let body = ReplyBody::of(&json!({ "toolUseId": null }));
    assert_eq!(body.tool_use_id, Some(Value::Null));
}

#[test]
fn a_value_that_is_not_an_object_reads_as_empty() {
    let array = json!(["go", "on", "tool-1"]);
    let body = ReplyBody::of(&array);
    assert_eq!((body.text, body.answers), (Value::Null, Value::Null));
    assert_eq!(body.tool_use_id, None);
    assert_eq!(ReplyAnswer::of(&array).answer, Value::Null);
    assert_eq!(QuestionText::of(&array).question, Value::Null);
}
