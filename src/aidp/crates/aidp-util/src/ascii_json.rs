//! JSON as pure ASCII, so a file survives any shell or code page on its way to an agent.

use crate::fs::write_atomic;
use serde_json::Value;
use std::io;
use std::path::Path;

/// `value` as pretty JSON with every non-ASCII character as `\uXXXX`, surrogate pairs included.
pub fn to_ascii_json(value: &Value) -> String {
    let text = format!("{value:#}");
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        if character.is_ascii() {
            escaped.push(character);
            continue;
        }
        let mut units = [0u16; 2];
        for unit in character.encode_utf16(&mut units) {
            escaped.push_str(&format!("\\u{unit:04x}"));
        }
    }
    escaped
}

/// Writes [`to_ascii_json`] of `value` to `path` atomically, creating its folder.
pub fn write_ascii_json(path: &Path, value: &Value) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    write_atomic(path, to_ascii_json(value).as_bytes())
}

#[cfg(test)]
#[path = "../tests/unit/ascii_json_tests.rs"]
mod tests;
