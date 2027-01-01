use serde::{Deserialize, Serialize};
use std::fmt;

/// A label of the closed set `T`, or the spelling a hand-written note holds instead.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum OpenLabel<T> {
    Known(T),
    Other(String),
}

impl<T: fmt::Display> fmt::Display for OpenLabel<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Known(value) => value.fmt(formatter),
            Self::Other(raw) => formatter.write_str(raw),
        }
    }
}
