//! The marker that replaces a secret in emitted text, the plain replacement, and the names of secrets.

pub const REDACTED: &str = "<redacted>";
/// Uppercase fragments that make an environment variable name a secret.
const SECRET_NAME_MARKERS: [&str; 7] = ["TOKEN", "KEY", "SECRET", "PASS", "AUTH", "CRED", "COOKIE"];
/// Whole `_`-separated words of an environment variable name that make it a secret (`PATH` is not).
const SECRET_NAME_WORDS: [&str; 1] = ["PAT"];

/// `text` with every occurrence of `secret` replaced by the marker; an empty secret masks nothing.
pub fn mask(text: &str, secret: &str) -> String {
    if secret.is_empty() {
        return text.to_string();
    }
    text.replace(secret, REDACTED)
}

/// True when the name of an environment variable marks its value as a secret.
pub fn is_secret_name(name: &str) -> bool {
    let upper = name.to_uppercase();
    SECRET_NAME_MARKERS
        .iter()
        .any(|marker| upper.contains(marker))
        || upper
            .split('_')
            .any(|word| SECRET_NAME_WORDS.contains(&word))
}

#[cfg(test)]
#[path = "../tests/unit/redaction_tests.rs"]
mod tests;
