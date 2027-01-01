use serde::Serialize;
use serde_json::Value;

use super::neutral_option::NeutralOption;

/// The neutral form of a question a card shows; a permission card has no `multiSelect`.
#[derive(Debug, Serialize)]
pub struct NeutralQuestion {
    pub question: Value,
    pub options: Vec<NeutralOption>,
    #[serde(rename = "multiSelect", skip_serializing_if = "Option::is_none")]
    pub multi_select: Option<bool>,
}

impl NeutralQuestion {
    pub fn new<'a>(
        question: Value,
        labels: impl IntoIterator<Item = &'a String>,
        multi_select: Option<bool>,
    ) -> Self {
        Self {
            question,
            options: labels
                .into_iter()
                .map(|label| NeutralOption {
                    label: label.clone(),
                })
                .collect(),
            multi_select,
        }
    }
}
