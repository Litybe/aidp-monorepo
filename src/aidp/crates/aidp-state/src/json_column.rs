//! JSON stored in a TEXT column.

use crate::state_error::StateError;
use serde::{de::DeserializeOwned, Serialize};

/// Serializes `value` to the text stored in a column.
pub fn to_json_text<T: Serialize>(value: &T) -> anyhow::Result<String> {
    Ok(serde_json::to_string(value).map_err(StateError::SerializeJson)?)
}

/// Parses the text of a column back into `T`.
pub fn from_json_text<T: DeserializeOwned>(text: &str) -> anyhow::Result<T> {
    Ok(serde_json::from_str(text).map_err(StateError::ParseJson)?)
}

#[cfg(test)]
#[path = "../tests/unit/json_column_tests.rs"]
mod tests;
