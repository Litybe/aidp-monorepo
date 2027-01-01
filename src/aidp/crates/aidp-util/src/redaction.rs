//! The marker that replaces a secret in emitted text, and the plain replacement.

pub const REDACTED: &str = "<redacted>";

/// `text` with every occurrence of `secret` replaced by the marker; an empty secret masks nothing.
pub fn mask(text: &str, secret: &str) -> String {
    if secret.is_empty() {
        return text.to_string();
    }
    text.replace(secret, REDACTED)
}

#[cfg(test)]
#[path = "../tests/unit/redaction_tests.rs"]
mod tests;
