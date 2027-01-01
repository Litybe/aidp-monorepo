//! Reading of argument values shared by several verbs.

use serde_json::{Map, Value};

/// The path meaning standard input.
pub const STDIN_SOURCE: &str = "-";

/// The text of the file `source`, or of standard input when it is `-`.
pub fn read_arg_or_stdin(source: &str) -> anyhow::Result<String> {
    if source == STDIN_SOURCE {
        return crate::stdin::read_to_string().map_err(|e| anyhow::anyhow!("read stdin: {e}"));
    }
    std::fs::read_to_string(source).map_err(|e| anyhow::anyhow!("read {source}: {e}"))
}

/// Parses `--inputs`, which must be a JSON object.
pub fn parse_inputs_json(raw: &str) -> anyhow::Result<Map<String, Value>> {
    match serde_json::from_str(raw).map_err(|e| anyhow::anyhow!("--inputs invalid JSON: {e}"))? {
        Value::Object(map) => Ok(map),
        _ => anyhow::bail!("--inputs must be a JSON object"),
    }
}

/// Folds repeatable `--input key=value` pairs into the inputs object.
/// A key given more than once accumulates into a JSON array, for `kind: list` inputs.
pub fn apply_key_value_inputs(map: &mut Map<String, Value>, input: &[(String, String)]) {
    for (key, value) in input {
        let val = Value::String(value.to_string());
        match map.get_mut(key.as_str()) {
            Some(Value::Array(arr)) => arr.push(val),
            Some(existing) => {
                let prev = existing.clone();
                *existing = Value::Array(vec![prev, val]);
            }
            None => {
                map.insert(key.to_string(), val);
            }
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/args_io_tests.rs"]
mod tests;
