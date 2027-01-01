//! Reads the JSON a model wrote in a reply.

use serde_json::Value;

const FENCE_OPEN: &str = "```json";
const FENCE_CLOSE: &str = "```";
const BACKSLASH: char = '\\';
const JSON_ESCAPES: &str = "\"\\/bfnrtu";

/// Parses the whole text as JSON, else the first fenced json block.
/// A text only rejected for its Windows paths is read again with those backslashes escaped.
pub fn parse_json_reply(text: &str) -> serde_json::Result<Value> {
    parse_whole_or_fenced(text).or_else(|first_error| {
        parse_whole_or_fenced(&escape_stray_backslashes(text)).map_err(|_| first_error)
    })
}

/// Doubles every backslash that does not start a JSON escape, as in `C:\\Users\\a`.
pub fn escape_stray_backslashes(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(current) = chars.next() {
        escaped.push(current);
        if current != BACKSLASH {
            continue;
        }
        match chars.peek() {
            Some(next) if JSON_ESCAPES.contains(*next) => {
                escaped.push(*next);
                chars.next();
            }
            _ => escaped.push(BACKSLASH),
        }
    }
    escaped
}

fn parse_whole_or_fenced(text: &str) -> serde_json::Result<Value> {
    serde_json::from_str::<Value>(text.trim()).or_else(|whole_error| match fenced_block(text) {
        Some(block) => serde_json::from_str(block),
        None => Err(whole_error),
    })
}

/// Returns the body of the first json fenced block.
fn fenced_block(text: &str) -> Option<&str> {
    let start = text.find(FENCE_OPEN)? + FENCE_OPEN.len();
    let rest = &text[start..];
    let end = rest.find(FENCE_CLOSE)?;
    Some(rest[..end].trim())
}

#[cfg(test)]
#[path = "../tests/unit/json_reply_tests.rs"]
mod tests;
