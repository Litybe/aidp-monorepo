use super::*;

#[test]
fn a_reply_with_assumptions_and_an_unanswered_question_is_valid() {
    let schema = reply_schema_value();
    let compiled = jsonschema::JSONSchema::compile(&schema).unwrap();
    let reply = serde_json::json!({
        "status": "completed",
        "summary": "done",
        "assumptions": [{ "choice": "keep the port", "reason": "already bound" }],
        "ask_user_questions": [{ "id": "q1", "question": "Which port?" }]
    });
    assert!(compiled.is_valid(&reply));
}
