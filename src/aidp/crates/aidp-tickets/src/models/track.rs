use crate::models::enums::word_error::WordError;
use serde::{Deserialize, Serialize};
use std::str::FromStr;

const EXPECTED: &str = "quick/standard/deep/bug";

aidp_util::string_enum! {
    /// Run depth a ticket is dispatched with; `bug` writes the failing repro test first.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub enum Track {
        Quick = "quick",
        Standard = "standard",
        Deep = "deep",
        Bug = "bug",
    }
}

impl FromStr for Track {
    type Err = anyhow::Error;

    /// Case-insensitive, surrounding whitespace ignored.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::from_label(&s.trim().to_ascii_lowercase()).ok_or_else(|| {
            WordError::Track {
                word: s.to_string(),
                expected: EXPECTED,
            }
            .into()
        })
    }
}

#[cfg(test)]
#[path = "../../tests/unit/track_tests.rs"]
mod tests;
