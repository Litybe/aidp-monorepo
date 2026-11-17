//! JSON stored in a TEXT column.

use anyhow::Context;
use serde::{de::DeserializeOwned, Serialize};

/// Serializes `value` to the text stored in a column.
pub fn to_json_text<T: Serialize>(value: &T) -> anyhow::Result<String> {
    serde_json::to_string(value).context("serializing a JSON column")
}

/// Parses the text of a column back into `T`.
pub fn from_json_text<T: DeserializeOwned>(text: &str) -> anyhow::Result<T> {
    serde_json::from_str(text).context("parsing a JSON column")
}

#[cfg(test)]
#[path = "../tests/unit/json_column_tests.rs"]
mod tests;
