use serde::Deserialize;

/// What a selection grows by; any other word selects by cell, as `simple` does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(from = "String")]
pub enum SelectKind {
    Simple,
    Semantic,
    Lines,
}

impl From<String> for SelectKind {
    fn from(word: String) -> Self {
        match word.as_str() {
            "semantic" => SelectKind::Semantic,
            "lines" => SelectKind::Lines,
            _ => SelectKind::Simple,
        }
    }
}
