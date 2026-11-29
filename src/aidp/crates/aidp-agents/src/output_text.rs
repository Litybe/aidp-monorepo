//! A tool result's content as text.

use serde_json::Value;

/// A tool result content as text: a string as is, nothing as empty, any other value as JSON.
pub fn output_text(output: &Value) -> String {
    match output {
        Value::String(text) => text.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

#[cfg(test)]
#[path = "../tests/unit/output_text_tests.rs"]
mod tests;
