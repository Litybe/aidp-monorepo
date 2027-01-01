//! The text of an agent question, for the step detail and the inbox entry.

use serde_json::Value;

/// One line per question: the text, then its option labels between brackets.
pub(super) fn summary(questions: &Value) -> String {
    questions
        .as_array()
        .into_iter()
        .flatten()
        .map(|question| {
            let text = question["question"].as_str().unwrap_or_default();
            let labels: Vec<&str> = question["options"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|option| option["label"].as_str())
                .collect();
            if labels.is_empty() {
                text.to_string()
            } else {
                format!("{text} [{}]", labels.join(" / "))
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}
