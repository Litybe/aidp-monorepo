use serde::Deserialize;

/// The step of a mouse selection; any other word moves its end, as `update` does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(from = "String")]
pub enum SelectPhase {
    Start,
    Update,
    Clear,
}

impl From<String> for SelectPhase {
    fn from(word: String) -> Self {
        match word.as_str() {
            "start" => SelectPhase::Start,
            "clear" => SelectPhase::Clear,
            _ => SelectPhase::Update,
        }
    }
}
