use super::*;
use aidp_agents::MessageImage;
use serde_json::json;

const REQUEST_ID: &str = "req-7";
const TOOL_USE_ID: &str = "toolu_9";
const PNG: &str = "image/png";
const JPEG: &str = "image/jpeg";
const PNG_DATA: &str = "iVBORw0KGgo=";
const JPEG_DATA: &str = "/9j/4AAQ";
const SECOND_QUESTION: &str = "Which toppings?";
const FIRST_QUESTION: &str = "Which crust?";
const TEXT: &str = "keep going, please";

fn legacy_content(text: Option<&str>, images: &[ImageBlock]) -> ReplyContent {
    if images.is_empty() {
        return ReplyContent::Text(text.unwrap_or_default().to_string());
    }
    let text_block = text.map(|text| {
        ContentBlock::Text(TextBlock {
            block_type: TextBlockType::Text,
            text: text.to_string(),
        })
    });
    let blocks = images.iter().cloned().map(ContentBlock::Image);
    ReplyContent::Blocks(text_block.into_iter().chain(blocks).collect())
}

fn legacy_message_line(text: Option<&str>, images: &[ImageBlock]) -> String {
    let message = UserStreamMessage {
        message_type: StreamMessageType::User,
        message: UserMessageBody {
            role: MessageRole::User,
            content: legacy_content(text, images),
        },
    };
    serde_json::to_value(message).unwrap().to_string() + "\n"
}

fn legacy_image(media_type: ImageMediaType, data: &str) -> ImageBlock {
    ImageBlock {
        block_type: ImageBlockType::Image,
        source: ImageSource {
            source_type: ImageSourceType::Base64,
            media_type,
            data: data.to_string(),
        },
    }
}

fn legacy_answer_line(
    questions: &Value,
    answers: &Value,
    request_id: Option<&str>,
    tool_use_id: &str,
) -> String {
    let empty = Vec::new();
    let lines: Vec<String> = questions
        .as_array()
        .unwrap_or(&empty)
        .iter()
        .enumerate()
        .map(|(i, q)| {
            let qt = q["question"].as_str().unwrap_or("");
            match answers.get(qt).or_else(|| answers.get(i.to_string())) {
                Some(a) => format!(
                    "- {qt}\n  → {}{}",
                    a["answer"].as_str().unwrap_or(""),
                    a["note"]
                        .as_str()
                        .map(|n| format!("\n  note: {n}"))
                        .unwrap_or_default()
                ),
                None => format!("- {qt}\n  (no answer)"),
            }
        })
        .collect();
    let value = if let Some(request_id) = request_id {
        let chosen: serde_json::Map<String, Value> = questions
            .as_array()
            .unwrap_or(&empty)
            .iter()
            .enumerate()
            .filter_map(|(i, q)| {
                let qt = q["question"].as_str()?;
                let a = answers.get(qt).or_else(|| answers.get(i.to_string()))?;
                let text = match &a["answer"] {
                    Value::Array(labels) => labels
                        .iter()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>()
                        .join(", "),
                    other => other.as_str().unwrap_or_default().to_string(),
                };
                let text = match a["note"].as_str() {
                    Some(note) => format!("{text} ({note})"),
                    None => text,
                };
                Some((qt.to_string(), Value::String(text)))
            })
            .collect();
        json!({
            "type": StreamMessageType::ControlResponse,
            "response": {
                "subtype": "success",
                "request_id": request_id,
                "response": {
                    "behavior": "allow",
                    "updatedInput": { "questions": questions, "answers": chosen },
                },
            },
        })
    } else {
        json!({
            "type": StreamMessageType::User,
            "message": { "role": MessageRole::User, "content": [{
                "type": "tool_result",
                "tool_use_id": tool_use_id,
                "content": format!("User answers:\n{}", lines.join("\n")),
            }] }
        })
    };
    value.to_string() + "\n"
}

fn legacy_interrupt_line(request_id: &str) -> String {
    json!({ "type": "control_request", "request_id": request_id, "request": { "subtype": "interrupt" } })
        .to_string()
        + "\n"
}

fn questions() -> Value {
    json!([
        { "question": FIRST_QUESTION, "header": "Crust", "options": [{ "label": "Thin" }, { "label": "Thick" }] },
        { "question": SECOND_QUESTION, "multiSelect": true, "options": [{ "label": "Ham" }, { "label": "Olives" }] },
    ])
}

fn answer_with(request_id: Option<&str>, answers: Value) -> QuestionAnswer {
    QuestionAnswer {
        request_id: request_id.map(str::to_string),
        tool_use_id: TOOL_USE_ID.to_string(),
        questions: questions(),
        answers,
    }
}

fn assert_answer_matches_legacy(request_id: Option<&str>, answers: Value) {
    let expected = legacy_answer_line(&questions(), &answers, request_id, TOOL_USE_ID);
    assert_eq!(
        answer_line(&answer_with(request_id, answers)).unwrap(),
        expected
    );
}

#[test]
fn a_text_follow_up_is_the_same_line_as_before() {
    let message = UserMessage {
        text: Some(TEXT.to_string()),
        images: Vec::new(),
    };
    let expected = legacy_message_line(Some(TEXT), &[]);
    assert_eq!(message_line(&message).unwrap(), expected);
    assert_eq!(
        expected,
        "{\"message\":{\"content\":\"keep going, please\",\"role\":\"user\"},\"type\":\"user\"}\n"
    );
}

#[test]
fn a_follow_up_with_images_is_the_same_line_as_before() {
    let message = UserMessage {
        text: Some(TEXT.to_string()),
        images: vec![
            MessageImage {
                media_type: PNG.to_string(),
                data_base64: PNG_DATA.to_string(),
            },
            MessageImage {
                media_type: JPEG.to_string(),
                data_base64: JPEG_DATA.to_string(),
            },
        ],
    };
    let images = [
        legacy_image(ImageMediaType::Png, PNG_DATA),
        legacy_image(ImageMediaType::Jpeg, JPEG_DATA),
    ];
    assert_eq!(
        message_line(&message).unwrap(),
        legacy_message_line(Some(TEXT), &images)
    );
}

#[test]
fn images_without_text_are_the_same_line_as_before() {
    let message = UserMessage {
        text: None,
        images: vec![MessageImage {
            media_type: PNG.to_string(),
            data_base64: PNG_DATA.to_string(),
        }],
    };
    let images = [legacy_image(ImageMediaType::Png, PNG_DATA)];
    assert_eq!(
        message_line(&message).unwrap(),
        legacy_message_line(None, &images)
    );
}

#[test]
fn an_image_of_an_unknown_media_type_is_refused() {
    let message = UserMessage {
        text: None,
        images: vec![MessageImage {
            media_type: "image/tiff".to_string(),
            data_base64: PNG_DATA.to_string(),
        }],
    };
    assert!(matches!(
        message_line(&message),
        Err(AgentError::Config(text)) if text == UNREADABLE_MESSAGE
    ));
}

#[test]
fn answering_a_control_request_is_the_same_line_as_before() {
    assert_answer_matches_legacy(
        Some(REQUEST_ID),
        json!({
            FIRST_QUESTION: { "answer": "Thin", "note": "crispy" },
            SECOND_QUESTION: { "answer": ["Ham", "Olives"] },
        }),
    );
}

#[test]
fn answers_by_index_and_unanswered_questions_are_the_same_line_as_before() {
    assert_answer_matches_legacy(Some(REQUEST_ID), json!({ "0": { "answer": "Thick" } }));
    assert_answer_matches_legacy(Some(REQUEST_ID), json!({}));
}

#[test]
fn the_control_response_bytes_are_pinned() {
    let answers = json!({ FIRST_QUESTION: { "answer": "Thin" } });
    assert_eq!(
        answer_line(&answer_with(Some(REQUEST_ID), answers)).unwrap(),
        concat!(
            "{\"response\":{\"request_id\":\"req-7\",\"response\":{\"behavior\":\"allow\",",
            "\"updatedInput\":{\"answers\":{\"Which crust?\":\"Thin\"},\"questions\":",
            "[{\"header\":\"Crust\",\"options\":[{\"label\":\"Thin\"},{\"label\":\"Thick\"}],",
            "\"question\":\"Which crust?\"},{\"multiSelect\":true,\"options\":[{\"label\":\"Ham\"},",
            "{\"label\":\"Olives\"}],\"question\":\"Which toppings?\"}]}},\"subtype\":\"success\"},",
            "\"type\":\"control_response\"}\n"
        )
    );
}

#[test]
fn answering_without_a_request_is_the_tool_result_line_as_before() {
    assert_answer_matches_legacy(
        None,
        json!({
            FIRST_QUESTION: { "answer": "Thin", "note": "crispy" },
        }),
    );
    assert_answer_matches_legacy(None, json!({ "1": { "answer": "Ham" } }));
}

#[test]
fn the_tool_result_bytes_are_pinned() {
    let answers = json!({ FIRST_QUESTION: { "answer": "Thin", "note": "crispy" } });
    assert_eq!(
        answer_line(&answer_with(None, answers)).unwrap(),
        concat!(
            "{\"message\":{\"content\":[{\"content\":\"User answers:\\n- Which crust?\\n  \u{2192} Thin",
            "\\n  note: crispy\\n- Which toppings?\\n  (no answer)\",\"tool_use_id\":\"toolu_9\",",
            "\"type\":\"tool_result\"}],\"role\":\"user\"},\"type\":\"user\"}\n"
        )
    );
}

#[test]
fn the_interrupt_line_is_the_same_as_before() {
    assert_eq!(
        interrupt_line(REQUEST_ID).unwrap(),
        legacy_interrupt_line(REQUEST_ID)
    );
    assert_eq!(
        interrupt_line(REQUEST_ID).unwrap(),
        "{\"request\":{\"subtype\":\"interrupt\"},\"request_id\":\"req-7\",\"type\":\"control_request\"}\n"
    );
}
