//! The text of an agent question, for the step detail and the inbox entry.

use serde_json::Value;

const FIELD_QUESTION: &str = "question";
const FIELD_OPTIONS: &str = "options";
const FIELD_LABEL: &str = "label";
const LINE_SEPARATOR: &str = "
";
const OPTION_SEPARATOR: &str = " / ";

/// One line per question: the text, then its option labels between brackets.
pub(super) fn summary(questions: &Value) -> String {
    questions
        .as_array()
        .into_iter()
        .flatten()
        .map(|question| {
            let text = question[FIELD_QUESTION].as_str().unwrap_or_default();
            let labels: Vec<&str> = question[FIELD_OPTIONS]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|option| option[FIELD_LABEL].as_str())
                .collect();
            if labels.is_empty() {
                text.to_string()
            } else {
                format!("{text} [{}]", labels.join(OPTION_SEPARATOR))
            }
        })
        .collect::<Vec<_>>()
        .join(LINE_SEPARATOR)
}
