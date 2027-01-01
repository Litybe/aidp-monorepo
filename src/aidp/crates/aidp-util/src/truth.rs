//! When a JSON value counts as true.

use serde_json::Value;

/// False for null, `false`, zero, `""`, `"false"`, `"0"` and an empty array or object.
pub fn is_truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::Number(number) => number.as_f64().is_some_and(|number| number != 0.0),
        Value::String(text) => !matches!(text.as_str(), "" | "false" | "0"),
        Value::Array(items) => !items.is_empty(),
        Value::Object(map) => !map.is_empty(),
    }
}

#[cfg(test)]
#[path = "../tests/unit/truth_tests.rs"]
mod tests;
