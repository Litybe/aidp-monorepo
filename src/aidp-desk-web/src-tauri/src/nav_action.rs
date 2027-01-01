use serde::Deserialize;

/// What `browser_navigate` is asked to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(from = "String")]
pub enum NavAction {
    Back,
    Reload,
    Url,
    Unknown,
}

impl From<String> for NavAction {
    fn from(word: String) -> Self {
        match word.as_str() {
            "back" => NavAction::Back,
            "reload" => NavAction::Reload,
            "url" => NavAction::Url,
            _ => NavAction::Unknown,
        }
    }
}
