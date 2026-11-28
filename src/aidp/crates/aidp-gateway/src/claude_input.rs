//! The stream-json lines the Claude provider writes to `claude`'s stdin, one builder per input.

use aidp_agents::{AgentError, QuestionAnswer, UserMessage};
use serde::Serialize;
use serde_json::{Map, Value};

use crate::models::constants::claude_stream::{
    ANSWERS_HEADING, FIELD_ANSWER, FIELD_NOTE, FIELD_QUESTION, LINE_END, NOTE_LABEL,
    NO_ANSWER_LINE, UNREADABLE_MESSAGE,
};
use crate::models::enums::{
    ContentBlockType, ControlSubtype, ImageBlockType, ImageMediaType, ImageSourceType, MessageRole,
    PermissionBehavior, StreamMessageType, TextBlockType,
};
use crate::models::{
    AnsweredQuestions, ContentBlock, ControlRequestBody, ControlRequestLine, ControlResponseBody,
    ControlResponseLine, ImageBlock, ImageSource, PermissionDecision, ReplyContent, TextBlock,
    ToolResultBlock, UserMessageBody, UserStreamMessage,
};

fn line_of(line: &impl Serialize) -> Result<String, AgentError> {
    let value = serde_json::to_value(line).map_err(std::io::Error::other)?;
    Ok(value.to_string() + LINE_END)
}

fn reply_content(message: &UserMessage) -> Result<ReplyContent, AgentError> {
    if message.images.is_empty() {
        return Ok(ReplyContent::Text(message.text.clone().unwrap_or_default()));
    }
    let text_block = message.text.as_ref().map(|text| {
        ContentBlock::Text(TextBlock {
            block_type: TextBlockType::Text,
            text: text.clone(),
        })
    });
    let mut blocks: Vec<ContentBlock> = text_block.into_iter().collect();
    for image in &message.images {
        let media_type = ImageMediaType::from_mime(&image.media_type)
            .ok_or_else(|| AgentError::Config(UNREADABLE_MESSAGE.to_string()))?;
        blocks.push(ContentBlock::Image(ImageBlock {
            block_type: ImageBlockType::Image,
            source: ImageSource {
                source_type: ImageSourceType::Base64,
                media_type,
                data: image.data_base64.clone(),
            },
        }));
    }
    Ok(ReplyContent::Blocks(blocks))
}

/// The user message line of a follow-up: the bare text, or a text block then the image blocks.
pub(crate) fn message_line(message: &UserMessage) -> Result<String, AgentError> {
    line_of(&UserStreamMessage {
        message_type: StreamMessageType::User,
        message: UserMessageBody {
            role: MessageRole::User,
            content: reply_content(message)?,
        },
    })
}

fn answer_of<'a>(answers: &'a Value, question: &str, index: usize) -> Option<&'a Value> {
    answers
        .get(question)
        .or_else(|| answers.get(index.to_string()))
}

fn question_entries(answer: &QuestionAnswer) -> impl Iterator<Item = (usize, Option<&str>)> {
    answer
        .questions
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .map(|(index, question)| (index, question[FIELD_QUESTION].as_str()))
}

/// The labels the owner chose, by question text; a multi-select joins its labels with `, `.
fn chosen_answers(answer: &QuestionAnswer) -> Map<String, Value> {
    question_entries(answer)
        .filter_map(|(index, question)| {
            let question = question?;
            let picked = answer_of(&answer.answers, question, index)?;
            let text = match &picked[FIELD_ANSWER] {
                Value::Array(labels) => labels
                    .iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(", "),
                other => other.as_str().unwrap_or_default().to_string(),
            };
            let text = match picked[FIELD_NOTE].as_str() {
                Some(note) => format!("{text} ({note})"),
                None => text,
            };
            Some((question.to_string(), Value::String(text)))
        })
        .collect()
}

/// The text of the tool result that carries the answers when no control request is pending.
fn answers_text(answer: &QuestionAnswer) -> String {
    let lines: Vec<String> = question_entries(answer)
        .map(|(index, question)| {
            let question = question.unwrap_or_default();
            match answer_of(&answer.answers, question, index) {
                Some(picked) => format!(
                    "- {question}\n  → {}{}",
                    picked[FIELD_ANSWER].as_str().unwrap_or(""),
                    picked[FIELD_NOTE]
                        .as_str()
                        .map(|note| format!("\n  {NOTE_LABEL}{note}"))
                        .unwrap_or_default()
                ),
                None => format!("- {question}\n  {NO_ANSWER_LINE}"),
            }
        })
        .collect();
    format!("{ANSWERS_HEADING}\n{}", lines.join("\n"))
}

/// The line answering a question: allow the pending `AskUserQuestion` request with the answers,
/// or a tool result when the question was not asked through a request.
pub(crate) fn answer_line(answer: &QuestionAnswer) -> Result<String, AgentError> {
    let Some(request_id) = &answer.request_id else {
        return line_of(&UserStreamMessage {
            message_type: StreamMessageType::User,
            message: UserMessageBody {
                role: MessageRole::User,
                content: ReplyContent::Blocks(vec![ContentBlock::ToolResult(ToolResultBlock {
                    block_type: ContentBlockType::ToolResult,
                    tool_use_id: answer.tool_use_id.clone(),
                    content: answers_text(answer),
                })]),
            },
        });
    };
    let updated_input = serde_json::to_value(AnsweredQuestions {
        questions: answer.questions.clone(),
        answers: chosen_answers(answer),
    })
    .map_err(std::io::Error::other)?;
    line_of(&ControlResponseLine {
        message_type: StreamMessageType::ControlResponse,
        response: ControlResponseBody {
            subtype: ControlSubtype::Success,
            request_id: request_id.clone(),
            response: PermissionDecision {
                behavior: PermissionBehavior::Allow,
                message: None,
                updated_input: Some(updated_input),
            },
        },
    })
}

/// The control request interrupting the current turn.
pub(crate) fn interrupt_line(request_id: &str) -> Result<String, AgentError> {
    line_of(&ControlRequestLine {
        message_type: StreamMessageType::ControlRequest,
        request_id: request_id.to_string(),
        request: ControlRequestBody {
            subtype: ControlSubtype::Interrupt,
        },
    })
}

#[cfg(test)]
#[path = "../tests/unit/claude_input_tests.rs"]
mod tests;
