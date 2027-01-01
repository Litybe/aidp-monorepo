//! The text of an agent question, for the step detail and the inbox entry.

use crate::models::agent_question::AgentQuestion;
use serde::Deserialize;
use serde_json::Value;

/// One line per question: the text, then its option labels between brackets.
pub(super) fn summary(questions: &Value) -> String {
    questions
        .as_array()
        .into_iter()
        .flatten()
        .map(|question| {
            let question = AgentQuestion::deserialize(question).unwrap_or_default();
            let options = question.options.unwrap_or_default();
            let text = question.question.unwrap_or_default();
            let labels: Vec<&str> = options
                .iter()
                .filter_map(|option| option["label"].as_str())
                .collect();
            if labels.is_empty() {
                text
            } else {
                format!("{text} [{}]", labels.join(" / "))
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}
